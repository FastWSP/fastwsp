//! A job started once on a worker thread that stays, its calls answered in turn: [`start_worker`].
//!
//! The twin of `startWorker` in `@fastwsp/host/worker` and of `fastwsp_host.worker.start_worker`
//! in Python. The job runs once, on a thread of its own, and what it gives is the worker's state.
//! Each call is a closure over that state, `FnOnce(&mut S, &Tools) -> R`, run on the worker's
//! thread one at a time in the order made (from any number of threads), and its [`Answer`] holds
//! what the closure gave and how it ran: its time inside the core and outside it, the memory at
//! its start and end, and the samples taken while it ran.
//!
//! ```
//! use fastwsp::ground::seed::Seed;
//! use fastwsp::law::table::{Keep, Role};
//! use fastwsp::make::data::{from_rule, ObservedFold, Points};
//! use fastwsp_host::worker::{start_worker, Options};
//!
//! // The job: table D5 and an empty fold of it, held by the worker until it ends.
//! let worker = start_worker(
//!     |_tools| {
//!         let table = from_rule("D5", Some(Seed(20261204))).unwrap();
//!         let Points::Classes(points) = table.points else { unreachable!() };
//!         let fold = ObservedFold::new(&table.domain, &table.classes, Keep::All).unwrap();
//!         (points, fold)
//!     },
//!     Options::new(),
//! )
//! .unwrap();
//!
//! // Two calls of 5 batches of D5's 512 points: the fold grows across them.
//! for _ in 0..2 {
//!     let answer = worker
//!         .call(|(points, fold), tools| {
//!             for _ in 0..5 {
//!                 tools.core(|| fold.add_all(points, Role::Aim)).unwrap();
//!             }
//!             fold.seen()
//!         })
//!         .unwrap();
//!     assert!(answer.measure.time.core <= answer.measure.time.total);
//!     println!("{} seen in {:?}", answer.result, answer.measure.time.total);
//! }
//! let digest = worker.call(|(_, fold), _| fold.digest()).unwrap().result;
//! assert_eq!(worker.call(|(_, fold), _| fold.seen()).unwrap().result, 5_120);
//! worker.end(); // the fold is dropped, on the worker's thread, before `end` returns
//! # assert_eq!(digest.len(), 64);
//! ```
//!
//! # What a thread can and cannot do
//!
//! The state is made on the worker's thread and never leaves it, so it need not be `Send`; the
//! [`Worker`] is `Send` and `Sync` whatever the state, and calls may be made from many threads at
//! once. A call's closure and its result cross between threads, so they are `Send`.
//!
//! A call that gives an error gives it as its result, as a `Result` of the caller's own, and the
//! worker stays. A call that panics ends the worker, as the state it leaves may be half changed:
//! the call and every call still waiting give [`Ended::Panic`], and so does every later one.
//!
//! A thread is not a process: nothing can stop a call while it runs, and the memory the state holds
//! is the process's own. [`Worker::end`] fails the calls still waiting and waits for the one
//! running; a long call can look at [`Tools::ending`] and return early. The state is dropped on the
//! worker's thread when the worker ends, before `end` returns, so its memory is given back to the
//! allocator then. Where a call must be stoppable from outside, or its memory given back to the
//! system whatever it did, the worker is a process: the Python twin is that form.
//!
//! Memory is what [`Options::memory`]'s reader gives, read on the worker's thread: the bytes in use
//! that a counting global allocator holds, for instance, or the process's resident memory. Without
//! a reader it is `None`.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::convert::Infallible;
use std::error::Error;
use std::fmt;
use std::io;
use std::mem;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle, ThreadId};
use std::time::{Duration, Instant};

/// The memory at a moment of the worker's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Sample {
    /// The time since the job began: one clock, running on through every call.
    pub t: Duration,
    /// The bytes [`Options::memory`]'s reader gave; `None` without a reader.
    pub memory: Option<u64>,
}

/// The time of the start or of a call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Times {
    /// Inside [`Tools::core`].
    pub core: Duration,
    /// The rest: `total` less `core`.
    pub other: Duration,
    /// From the start or the call's beginning to its end.
    pub total: Duration,
}

/// The memory when the start or a call began and when it ended, as [`Options::memory`]'s reader
/// gave it; each `None` without a reader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Memory {
    /// When it began.
    pub start: Option<u64>,
    /// When it ended.
    pub end: Option<u64>,
    /// `end` less `start`, which is below zero when a reader of bytes in use saw some given back.
    pub grew: Option<i64>,
}

impl Memory {
    fn between(start: Option<u64>, end: Option<u64>) -> Self {
        let grew = match (start, end) {
            (Some(a), Some(b)) => i64::try_from(i128::from(b) - i128::from(a)).ok(),
            _ => None,
        };
        Self { start, end, grew }
    }
}

/// How the start or a call ran.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Measure {
    /// The version of the core this crate was built with, `fastwsp::VERSION`.
    pub version: &'static str,
    /// Its time.
    pub time: Times,
    /// Its memory.
    pub memory: Memory,
    /// The samples taken while it ran: always one at its beginning and one at its end, and
    /// between them at most one every [`Options::every`], after [`Tools::core`] and at
    /// [`Tools::sample`].
    pub samples: Vec<Sample>,
}

/// What a call gave, and how it ran.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Answer<R> {
    /// What the call's closure gave.
    pub result: R,
    /// How it ran.
    pub measure: Measure,
}

/// Why a worker ended, which every call it did not answer gives.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Ended {
    /// [`Worker::end`] was called.
    End,
    /// The [`Worker`] was dropped.
    Dropped,
    /// A call panicked, with this message; the state it left is never used again.
    Panic(String),
}

impl fmt::Display for Ended {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::End => f.write_str("the worker has ended"),
            Self::Dropped => f.write_str("the worker was dropped"),
            Self::Panic(message) => write!(f, "the worker ended as a call panicked: {message}"),
        }
    }
}

impl Error for Ended {}

/// Why a worker did not start.
#[derive(Debug)]
#[non_exhaustive]
pub enum StartError<E> {
    /// The job gave this error ([`try_start_worker`]).
    Job(E),
    /// The job panicked, with this message.
    Panic(String),
    /// The worker's thread could not be made.
    Spawn(io::Error),
}

impl<E: fmt::Display> fmt::Display for StartError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Job(error) => write!(f, "the worker's job failed: {error}"),
            Self::Panic(message) => write!(f, "the worker's job panicked: {message}"),
            Self::Spawn(error) => write!(f, "the worker's thread could not be made: {error}"),
        }
    }
}

impl<E: Error + 'static> Error for StartError<E> {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Job(error) => Some(error),
            Self::Panic(_) => None,
            Self::Spawn(error) => Some(error),
        }
    }
}

type Reader = Box<dyn FnMut() -> u64 + Send>;
type OnSample = Box<dyn FnMut(&Sample) + Send>;

/// How a worker is started: [`Options::new`], then what differs.
pub struct Options {
    every: Duration,
    memory: Option<Reader>,
    on_sample: Option<OnSample>,
    name: String,
    stack_size: Option<usize>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            every: Duration::from_millis(25),
            memory: None,
            on_sample: None,
            name: "fastwsp-worker".to_owned(),
            stack_size: None,
        }
    }
}

impl Options {
    /// Samples at most every 25 ms, no memory reader, no `on_sample`, the thread named
    /// `fastwsp-worker` with the platform's stack size.
    pub fn new() -> Self {
        Self::default()
    }

    /// The least time between two samples a call takes after [`Tools::core`] or at
    /// [`Tools::sample`]; the first and the last of each are taken whatever it is.
    /// `Duration::ZERO` takes every one; `Duration::MAX` only the first and the last.
    #[must_use]
    pub fn every(mut self, every: Duration) -> Self {
        self.every = every;
        self
    }

    /// The reader of the memory that samples and measures hold, called on the worker's thread:
    /// a counting global allocator's bytes in use, for instance. The samples a call has taken are
    /// held when its end is read, so with such a reader its end counts them too, and how many there
    /// are follows the call's time; [`Options::every`] with `Duration::MAX` keeps them to two.
    #[must_use]
    pub fn memory(mut self, reader: impl FnMut() -> u64 + Send + 'static) -> Self {
        self.memory = Some(Box::new(reader));
        self
    }

    /// Called with every sample as it is taken, on the worker's thread, so a long call can be
    /// watched while it runs.
    #[must_use]
    pub fn on_sample(mut self, on_sample: impl FnMut(&Sample) + Send + 'static) -> Self {
        self.on_sample = Some(Box::new(on_sample));
        self
    }

    /// The worker thread's name.
    #[must_use]
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    /// The worker thread's stack, in bytes.
    #[must_use]
    pub fn stack_size(mut self, bytes: usize) -> Self {
        self.stack_size = Some(bytes);
        self
    }
}

impl fmt::Debug for Options {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Options")
            .field("every", &self.every)
            .field("memory", &self.memory.is_some())
            .field("on_sample", &self.on_sample.is_some())
            .field("name", &self.name)
            .field("stack_size", &self.stack_size)
            .finish()
    }
}

/// What the job and every call hold beside the state: the clock of the core's calls, samples,
/// and whether the worker is ending.
pub struct Tools {
    begun: Instant,
    every: Duration,
    spent: Cell<Duration>,
    depth: Cell<u32>,
    last: Cell<Option<Duration>>,
    samples: RefCell<Vec<Sample>>,
    memory: RefCell<Option<Reader>>,
    on_sample: RefCell<Option<OnSample>>,
    ending: Arc<AtomicBool>,
}

/// Where a start or a call began.
struct Span {
    at: Instant,
    core: Duration,
    start: Option<u64>,
}

impl Tools {
    /// Calls `f` and counts its time as the core's, [`Times::core`]; a call inside another counts
    /// once. After the outermost, a sample is taken unless one was less than
    /// [`Options::every`] ago.
    pub fn core<T>(&self, f: impl FnOnce() -> T) -> T {
        let at = Instant::now();
        self.depth.set(self.depth.get() + 1);
        let out = f();
        self.depth.set(self.depth.get() - 1);
        if self.depth.get() == 0 {
            self.spent.set(self.spent.get() + at.elapsed());
            self.take(false);
        }
        out
    }

    /// A sample of the memory now, unless one was taken less than [`Options::every`] ago.
    pub fn sample(&self) {
        self.take(false);
    }

    /// Whether the worker is ending: [`Worker::end`] was called, or the worker dropped. A long call
    /// can look at it and return early, as nothing else stops it.
    pub fn ending(&self) -> bool {
        self.ending.load(Ordering::Acquire)
    }

    fn new(options: &mut Options, ending: Arc<AtomicBool>) -> Self {
        Self {
            begun: Instant::now(),
            every: options.every,
            spent: Cell::new(Duration::ZERO),
            depth: Cell::new(0),
            last: Cell::new(None),
            samples: RefCell::new(Vec::new()),
            memory: RefCell::new(options.memory.take()),
            on_sample: RefCell::new(options.on_sample.take()),
            ending,
        }
    }

    /// Takes a sample unless one was taken less than `every` ago and `force` is false; the memory
    /// it read.
    fn take(&self, force: bool) -> Option<u64> {
        let t = self.begun.elapsed();
        if !force
            && self
                .last
                .get()
                .is_some_and(|last| t.saturating_sub(last) < self.every)
        {
            return None;
        }
        self.last.set(Some(t));
        let memory = self.memory.borrow_mut().as_mut().map(|read| read());
        let sample = Sample { t, memory };
        self.samples.borrow_mut().push(sample);
        if let Some(on_sample) = self.on_sample.borrow_mut().as_mut() {
            on_sample(&sample);
        }
        memory
    }

    fn span(&self) -> Span {
        let at = Instant::now();
        self.samples.borrow_mut().clear();
        let core = self.spent.get();
        let start = self.take(true);
        Span { at, core, start }
    }

    fn stop(&self, span: Span) -> Measure {
        let end = self.take(true);
        let total = span.at.elapsed();
        let core = self.spent.get().saturating_sub(span.core);
        Measure {
            version: fastwsp::VERSION,
            time: Times {
                core,
                other: total.saturating_sub(core),
                total,
            },
            memory: Memory::between(span.start, end),
            samples: mem::take(&mut *self.samples.borrow_mut()),
        }
    }
}

impl fmt::Debug for Tools {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Tools")
            .field("every", &self.every)
            .field("ending", &self.ending())
            .finish_non_exhaustive()
    }
}

type Run<S> = Box<dyn FnOnce(&mut S, &Tools) + Send>;
type Fail = Box<dyn FnOnce(Ended) + Send>;

/// A call waiting: what runs it, and what fails it if it never runs.
struct Entry<S> {
    id: u64,
    run: Run<S>,
    fail: Fail,
}

struct Queue<S> {
    calls: VecDeque<Entry<S>>,
    next: u64,
    ended: Option<Ended>,
    gone: bool,
}

/// What a worker's handle and its thread share: the calls waiting, why it ended, and whether its
/// thread is gone (its state dropped).
struct Shared<S> {
    queue: Mutex<Queue<S>>,
    wake: Condvar,
    ending: Arc<AtomicBool>,
}

impl<S> Shared<S> {
    fn lock(&self) -> MutexGuard<'_, Queue<S>> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Ends the worker for `why` unless it has ended, every call waiting failed with it; the
    /// reason it ended, the first.
    fn finish(&self, why: Ended) -> Ended {
        let mut queue = self.lock();
        if let Some(first) = &queue.ended {
            return first.clone();
        }
        queue.ended = Some(why.clone());
        self.ending.store(true, Ordering::Release);
        let waiting: Vec<Entry<S>> = queue.calls.drain(..).collect();
        drop(queue);
        self.wake.notify_all();
        // Outside the lock, as dropping a call's closure runs the caller's code.
        for Entry { fail, .. } in waiting {
            fail(why.clone());
        }
        why
    }
}

/// Withdrawing a call, seen from a [`Pending`], which knows nothing of the state.
trait Withdraw: Send + Sync {
    fn withdraw(&self, id: u64) -> bool;
}

impl<S: 'static> Withdraw for Shared<S> {
    fn withdraw(&self, id: u64) -> bool {
        let mut queue = self.lock();
        let Some(at) = queue.calls.iter().position(|entry| entry.id == id) else {
            return false;
        };
        let entry = queue.calls.remove(at);
        drop(queue);
        drop(entry);
        true
    }
}

/// Sets `gone` when the worker's thread ends, its state dropped, however it ends.
struct Gone<'a, S>(&'a Shared<S>);

impl<S> Drop for Gone<'_, S> {
    fn drop(&mut self) {
        self.0.lock().gone = true;
        self.0.wake.notify_all();
    }
}

type Outcome<R> = Option<Result<Answer<R>, Ended>>;

/// Where a call's answer is put.
struct Slot<R> {
    value: Mutex<Outcome<R>>,
    done: Condvar,
}

impl<R> Slot<R> {
    fn lock(&self) -> MutexGuard<'_, Outcome<R>> {
        self.value.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn put(&self, outcome: Result<Answer<R>, Ended>) {
        let mut value = self.lock();
        if value.is_none() {
            *value = Some(outcome);
            self.done.notify_all();
        }
    }
}

/// A call sent and not yet waited for: [`Worker::send`]. Dropping it leaves the call to run, its
/// answer dropped.
pub struct Pending<R> {
    id: u64,
    slot: Arc<Slot<R>>,
    queue: Arc<dyn Withdraw>,
}

impl<R> Pending<R> {
    /// Waits for the call's answer, or for why the worker ended before it answered.
    pub fn wait(self) -> Result<Answer<R>, Ended> {
        let mut value = self.slot.lock();
        loop {
            if let Some(outcome) = value.take() {
                return outcome;
            }
            value = self
                .slot
                .done
                .wait(value)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Waits at most `timeout` for what [`Pending::wait`] gives, and gives the call back if it
    /// has not been answered by then.
    pub fn wait_timeout(self, timeout: Duration) -> Result<Result<Answer<R>, Ended>, Self> {
        let outcome = {
            let value = self.slot.lock();
            let (mut value, _) = self
                .slot
                .done
                .wait_timeout_while(value, timeout, |value| value.is_none())
                .unwrap_or_else(PoisonError::into_inner);
            value.take()
        };
        outcome.ok_or(self)
    }

    /// Whether the call has been answered, or the worker ended before it was, so that
    /// [`Pending::wait`] would not wait.
    pub fn is_settled(&self) -> bool {
        self.slot.lock().is_some()
    }

    /// Takes the call out of the queue if it is still waiting there, so it never runs; gives it
    /// back if it is running or has been answered, as nothing stops a call once it runs.
    pub fn withdraw(self) -> Result<(), Self> {
        if self.queue.withdraw(self.id) {
            Ok(())
        } else {
            Err(self)
        }
    }
}

impl<R> fmt::Debug for Pending<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Pending")
            .field("id", &self.id)
            .field("settled", &self.is_settled())
            .finish_non_exhaustive()
    }
}

/// A job started on a worker thread that stays: [`start_worker`]. Its state lives on that thread
/// until the worker ends, and its calls run there one at a time, in the order made.
///
/// Dropping it ends it as [`Worker::end`] does, without waiting: the calls still waiting give
/// [`Ended::Dropped`], and the running one runs to its end before the state is dropped.
pub struct Worker<S: 'static> {
    shared: Arc<Shared<S>>,
    measure: Measure,
    thread: ThreadId,
    handle: Mutex<Option<JoinHandle<()>>>,
}

impl<S: 'static> Worker<S> {
    /// How the job ran: its time, its memory and its samples.
    pub fn measure(&self) -> &Measure {
        &self.measure
    }

    /// Queues the call `f` and gives it as a [`Pending`], without waiting. Calls run one at a time
    /// on the worker's thread, in the order sent. If the worker has ended, the call never runs and
    /// gives why.
    pub fn send<R, F>(&self, f: F) -> Pending<R>
    where
        R: Send + 'static,
        F: FnOnce(&mut S, &Tools) -> R + Send + 'static,
    {
        let slot = Arc::new(Slot {
            value: Mutex::new(None),
            done: Condvar::new(),
        });
        let queue: Arc<dyn Withdraw> = self.shared.clone();
        let mut calls = self.shared.lock();
        if let Some(why) = &calls.ended {
            slot.put(Err(why.clone()));
            return Pending { id: 0, slot, queue };
        }
        calls.next += 1;
        let id = calls.next;
        let (ran, failed) = (Arc::clone(&slot), Arc::clone(&slot));
        calls.calls.push_back(Entry {
            id,
            run: Box::new(move |state, tools| {
                let span = tools.span();
                let result = f(state, tools);
                let measure = tools.stop(span);
                ran.put(Ok(Answer { result, measure }));
            }),
            fail: Box::new(move |why| failed.put(Err(why))),
        });
        drop(calls);
        self.shared.wake.notify_all();
        Pending { id, slot, queue }
    }

    /// Calls `f` with the state and waits for its [`Answer`]: [`Worker::send`], then
    /// [`Pending::wait`]. A call made from the worker's own thread, inside another call, would wait
    /// for itself; queue it with [`Worker::send`] instead.
    pub fn call<R, F>(&self, f: F) -> Result<Answer<R>, Ended>
    where
        R: Send + 'static,
        F: FnOnce(&mut S, &Tools) -> R + Send + 'static,
    {
        self.send(f).wait()
    }

    /// Ends the worker: every call still waiting gives [`Ended::End`], and so does every later
    /// one. Waits for the running call to end and the state to be dropped (unless called from the
    /// worker's own thread, inside a call, which cannot wait for itself), and gives why the worker
    /// ended: the first reason, if it had ended already.
    pub fn end(&self) -> Ended {
        let why = self.shared.finish(Ended::End);
        if thread::current().id() == self.thread {
            return why;
        }
        let mut queue = self.shared.lock();
        while !queue.gone {
            queue = self
                .shared
                .wake
                .wait(queue)
                .unwrap_or_else(PoisonError::into_inner);
        }
        drop(queue);
        let handle = self
            .handle
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(handle) = handle {
            // The thread catches the job's panics; one in dropping the state is the state's own.
            let _ = handle.join();
        }
        why
    }

    /// Why the worker ended, once it has: [`Worker::end`], or a call that panicked.
    pub fn ended(&self) -> Option<Ended> {
        self.shared.lock().ended.clone()
    }
}

impl<S: 'static> Drop for Worker<S> {
    fn drop(&mut self) {
        self.shared.finish(Ended::Dropped);
    }
}

impl<S: 'static> fmt::Debug for Worker<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Worker")
            .field("ended", &self.ended())
            .field("measure", &self.measure)
            .finish_non_exhaustive()
    }
}

/// Starts `job` on a worker thread that stays until [`Worker::end`], or until the [`Worker`] is
/// dropped. The job runs once, there, and what it gives is the state every call is given. Waits
/// for the job to end; a job that panics fails the start with [`StartError::Panic`].
pub fn start_worker<S, F>(job: F, options: Options) -> Result<Worker<S>, StartError<Infallible>>
where
    S: 'static,
    F: FnOnce(&Tools) -> S + Send + 'static,
{
    try_start_worker(move |tools| Ok(job(tools)), options)
}

/// [`start_worker`] for a job that can fail: an error it gives fails the start with
/// [`StartError::Job`].
pub fn try_start_worker<S, E, F>(job: F, mut options: Options) -> Result<Worker<S>, StartError<E>>
where
    S: 'static,
    E: Send + 'static,
    F: FnOnce(&Tools) -> Result<S, E> + Send + 'static,
{
    let ending = Arc::new(AtomicBool::new(false));
    let shared = Arc::new(Shared {
        queue: Mutex::new(Queue {
            calls: VecDeque::new(),
            next: 0,
            ended: None,
            gone: false,
        }),
        wake: Condvar::new(),
        ending: Arc::clone(&ending),
    });
    let (started, start) = mpsc::sync_channel::<Result<Measure, StartError<E>>>(1);
    let mut builder = thread::Builder::new().name(mem::take(&mut options.name));
    if let Some(bytes) = options.stack_size {
        builder = builder.stack_size(bytes);
    }
    let inner = Arc::clone(&shared);
    let handle = builder
        .spawn(move || {
            let _gone = Gone(&inner);
            let tools = Tools::new(&mut options, ending);
            let outcome = catch_unwind(AssertUnwindSafe(|| {
                let span = tools.span();
                job(&tools).map(|state| (state, tools.stop(span)))
            }));
            let state = match outcome {
                Ok(Ok((state, measure))) => {
                    let _ = started.send(Ok(measure));
                    state
                }
                Ok(Err(error)) => {
                    let _ = started.send(Err(StartError::Job(error)));
                    return;
                }
                Err(panic) => {
                    let _ = started.send(Err(StartError::Panic(message(&*panic))));
                    return;
                }
            };
            drop(started);
            serve(state, &tools, &inner);
        })
        .map_err(StartError::Spawn)?;
    let thread = handle.thread().id();
    match start.recv() {
        Ok(Ok(measure)) => Ok(Worker {
            shared,
            measure,
            thread,
            handle: Mutex::new(Some(handle)),
        }),
        Ok(Err(error)) => {
            let _ = handle.join();
            Err(error)
        }
        Err(_) => {
            let _ = handle.join();
            Err(StartError::Panic(
                "the worker's thread ended before its job did".to_owned(),
            ))
        }
    }
}

/// The worker's thread once the job has given its state: each call in turn until the worker ends,
/// then the state dropped.
fn serve<S>(mut state: S, tools: &Tools, shared: &Shared<S>) {
    loop {
        let entry = {
            let mut queue = shared.lock();
            loop {
                if queue.ended.is_some() {
                    break None;
                }
                if let Some(entry) = queue.calls.pop_front() {
                    break Some(entry);
                }
                queue = shared
                    .wake
                    .wait(queue)
                    .unwrap_or_else(PoisonError::into_inner);
            }
        };
        let Some(Entry { run, fail, .. }) = entry else {
            break;
        };
        if let Err(panic) = catch_unwind(AssertUnwindSafe(|| run(&mut state, tools))) {
            let why = Ended::Panic(message(&*panic));
            fail(why.clone());
            shared.finish(why);
            break;
        }
    }
    drop(state);
}

fn message(panic: &(dyn Any + Send)) -> String {
    if let Some(text) = panic.downcast_ref::<&str>() {
        (*text).to_owned()
    } else if let Some(text) = panic.downcast_ref::<String>() {
        text.clone()
    } else {
        "a panic with no message".to_owned()
    }
}
