//! `fastwsp_host::worker`: a job started once on a worker thread that stays, its calls answered in
//! turn. The memory a worker gives back when it ends is tested on its own, in memory.rs.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use fastwsp::ground::seed::Seed;
use fastwsp::law::table::{Keep, Point, Role};
use fastwsp::make::data::{from_rule, ObservedFold, Points};
use fastwsp_host::worker::{start_worker, try_start_worker, Ended, Options, StartError, Worker};

fn d5() -> (Vec<Point>, ObservedFold) {
    let table = from_rule("D5", Some(Seed(20261204))).unwrap();
    let Points::Classes(points) = table.points else {
        unreachable!("D5 is a table of classes")
    };
    let fold = ObservedFold::new(&table.domain, &table.classes, Keep::All).unwrap();
    (points, fold)
}

#[test]
fn the_state_stays_across_calls() {
    let worker = start_worker(|_| d5(), Options::new()).unwrap();
    for n in 1..=2 {
        let answer = worker
            .call(|(points, fold), tools| {
                for _ in 0..3 {
                    tools.core(|| fold.add_all(points, Role::Aim)).unwrap();
                }
                fold.seen()
            })
            .unwrap();
        assert_eq!(answer.result, n * 3 * 512);
    }
    let digest = worker.call(|(_, fold), _| fold.digest()).unwrap().result;
    let (points, mut fold) = d5();
    for _ in 0..6 {
        fold.add_all(&points, Role::Aim).unwrap();
    }
    assert_eq!(
        digest,
        fold.digest(),
        "the worker's fold is the fold made here"
    );
    assert_eq!(worker.end(), Ended::End);
}

#[test]
fn calls_run_in_the_order_made_from_every_thread() {
    let worker = start_worker(|_| Vec::<(usize, usize)>::new(), Options::new()).unwrap();
    thread::scope(|scope| {
        for who in 0..4 {
            let worker = &worker;
            scope.spawn(move || {
                let pending: Vec<_> = (0..25)
                    .map(|i| {
                        worker.send(move |seen: &mut Vec<(usize, usize)>, _| seen.push((who, i)))
                    })
                    .collect();
                for call in pending {
                    call.wait().unwrap();
                }
            });
        }
    });
    let seen = worker.call(|seen, _| seen.clone()).unwrap().result;
    assert_eq!(seen.len(), 100);
    for who in 0..4 {
        let mine: Vec<usize> = seen
            .iter()
            .filter(|(w, _)| *w == who)
            .map(|(_, i)| *i)
            .collect();
        assert_eq!(
            mine,
            (0..25).collect::<Vec<_>>(),
            "thread {who}'s calls ran in its order"
        );
    }
}

#[test]
fn a_call_measures_its_time_inside_the_core_and_outside() {
    let worker = start_worker(|_| (), Options::new()).unwrap();
    let start = worker.measure();
    assert_eq!(start.version, fastwsp::VERSION);
    assert_eq!(start.samples.len(), 2, "the start's first and last samples");
    assert_eq!(start.memory.start, None, "no reader, no memory");
    let answer = worker
        .call(|_, tools| {
            tools.core(|| thread::sleep(Duration::from_millis(30)));
            thread::sleep(Duration::from_millis(30));
            7
        })
        .unwrap();
    let time = answer.measure.time;
    assert_eq!(answer.result, 7);
    assert!(time.core >= Duration::from_millis(30), "{time:?}");
    assert!(time.other >= Duration::from_millis(30), "{time:?}");
    assert_eq!(time.core + time.other, time.total);
    assert_eq!(answer.measure.memory.grew, None);
}

#[test]
fn samples_read_the_memory_and_reach_on_sample() {
    let bytes = Arc::new(AtomicU64::new(1_000));
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (read, keep) = (Arc::clone(&bytes), Arc::clone(&seen));
    let options = Options::new()
        .every(Duration::ZERO)
        .memory(move || read.load(Ordering::SeqCst))
        .on_sample(move |sample| keep.lock().unwrap().push(*sample));
    let worker = start_worker(|_| (), options).unwrap();
    assert_eq!(worker.measure().memory.grew, Some(0));
    let step = Arc::clone(&bytes);
    let answer = worker
        .call(move |_, tools| {
            for _ in 0..3 {
                tools.core(|| step.fetch_add(500, Ordering::SeqCst));
            }
        })
        .unwrap();
    let measure = answer.measure;
    assert_eq!(
        measure.samples.len(),
        5,
        "the first, one after each core call, the last"
    );
    let memory: Vec<_> = measure.samples.iter().map(|s| s.memory.unwrap()).collect();
    assert_eq!(memory, [1_000, 1_500, 2_000, 2_500, 2_500]);
    assert_eq!(
        (
            measure.memory.start,
            measure.memory.end,
            measure.memory.grew
        ),
        (Some(1_000), Some(2_500), Some(1_500))
    );
    assert!(
        measure.samples.windows(2).all(|w| w[0].t <= w[1].t),
        "one clock"
    );
    let given = seen.lock().unwrap().clone();
    assert_eq!(given.len(), 2 + 5, "the start's samples and the call's");
    assert_eq!(given[2..], measure.samples[..]);

    // A worker that samples only the first and the last.
    let worker = start_worker(|_| (), Options::new().every(Duration::MAX)).unwrap();
    let answer = worker
        .call(|_, tools| {
            for _ in 0..3 {
                tools.core(|| ());
                tools.sample();
            }
        })
        .unwrap();
    assert_eq!(answer.measure.samples.len(), 2);
}

#[test]
fn a_waiting_call_can_be_withdrawn_and_a_running_one_cannot() {
    let worker = start_worker(|_| 0u32, Options::new()).unwrap();
    let (go, wait) = mpsc::channel::<()>();
    let (running, is_running) = mpsc::channel::<()>();
    let first = worker.send(move |n, _| {
        running.send(()).unwrap();
        wait.recv().unwrap();
        *n += 1;
    });
    is_running.recv().unwrap();
    let second = worker.send(|n, _| *n += 10);
    assert!(second.withdraw().is_ok(), "a call waiting is taken out");
    let first = first.withdraw().expect_err("a running call is given back");
    go.send(()).unwrap();
    first.wait().unwrap();
    assert_eq!(
        worker.call(|n, _| *n).unwrap().result,
        1,
        "the withdrawn call never ran"
    );
}

#[test]
fn wait_timeout_gives_the_call_back_until_it_is_answered() {
    let worker = start_worker(|_| (), Options::new()).unwrap();
    let (go, wait) = mpsc::channel::<()>();
    let mut pending = worker.send(move |_, _| wait.recv().unwrap());
    pending = pending
        .wait_timeout(Duration::from_millis(20))
        .expect_err("not yet answered");
    assert!(!pending.is_settled());
    go.send(()).unwrap();
    let answer = pending
        .wait_timeout(Duration::from_secs(10))
        .expect("answered");
    assert!(answer.is_ok());
}

#[test]
fn a_call_that_panics_ends_the_worker() {
    let worker = start_worker(|_| 0u32, Options::new()).unwrap();
    let (go, wait) = mpsc::channel::<()>();
    let (running, is_running) = mpsc::channel::<()>();
    let bad = worker.send(move |_, _| {
        running.send(()).unwrap();
        wait.recv().unwrap();
        panic!("the state is half changed");
    });
    is_running.recv().unwrap();
    let behind = worker.send(|n, _| *n);
    go.send(()).unwrap();
    let why = Ended::Panic("the state is half changed".to_owned());
    assert_eq!(bad.wait().unwrap_err(), why);
    assert_eq!(
        behind.wait().unwrap_err(),
        why,
        "the calls waiting give the same"
    );
    assert_eq!(
        worker.call(|n, _| *n).unwrap_err(),
        why,
        "and every later call"
    );
    assert_eq!(worker.ended(), Some(why.clone()));
    assert_eq!(worker.end(), why, "end gives the first reason");
}

#[test]
fn a_call_that_fails_gives_its_error_and_the_worker_stays() {
    let worker = start_worker(|_| 0u32, Options::new()).unwrap();
    let failed = worker.call(|_, _| "x".parse::<u32>()).unwrap().result;
    assert!(failed.is_err());
    assert_eq!(worker.call(|n, _| *n + 1).unwrap().result, 1);
    assert_eq!(worker.ended(), None);
}

#[test]
fn a_start_that_fails_or_panics_gives_why() {
    let failed = try_start_worker(|_| Err::<(), _>("no table"), Options::new()).unwrap_err();
    assert!(matches!(failed, StartError::Job("no table")), "{failed:?}");
    let panicked = start_worker(|_| -> () { panic!("no job") }, Options::new()).unwrap_err();
    assert!(
        matches!(&panicked, StartError::Panic(m) if m == "no job"),
        "{panicked:?}"
    );
    assert_eq!(panicked.to_string(), "the worker's job panicked: no job");
}

/// A state that says when it is dropped.
struct Flag(Arc<AtomicBool>);

impl Drop for Flag {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

#[test]
fn end_fails_the_waiting_calls_and_waits_for_the_running_one() {
    let dropped = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&dropped);
    let worker = start_worker(move |_| Flag(flag), Options::new().name("ended")).unwrap();
    let (running, is_running) = mpsc::channel::<()>();
    let long = worker.send(move |_, _| {
        assert_eq!(thread::current().name(), Some("ended"));
        running.send(()).unwrap();
        thread::sleep(Duration::from_millis(50));
        "done"
    });
    is_running.recv().unwrap();
    let behind = worker.send(|_, _| "never");
    let at = Instant::now();
    assert_eq!(worker.end(), Ended::End);
    assert!(
        at.elapsed() >= Duration::from_millis(20),
        "end waited for the running call"
    );
    assert!(
        dropped.load(Ordering::SeqCst),
        "the state is dropped before end returns"
    );
    assert_eq!(
        long.wait().unwrap().result,
        "done",
        "the running call ran to its end"
    );
    assert_eq!(behind.wait().unwrap_err(), Ended::End);
    assert_eq!(worker.call(|_, _| ()).unwrap_err(), Ended::End);
    assert_eq!(worker.end(), Ended::End, "a second end gives the same");
}

#[test]
fn a_long_call_sees_the_worker_ending() {
    let worker = Arc::new(start_worker(|_| (), Options::new()).unwrap());
    let (running, is_running) = mpsc::channel::<()>();
    let spin = worker.send(move |_, tools| {
        running.send(()).unwrap();
        let mut turns = 0u64;
        while !tools.ending() {
            turns += 1;
            thread::yield_now();
        }
        turns
    });
    is_running.recv().unwrap();
    let ender = Arc::clone(&worker);
    thread::spawn(move || ender.end()).join().unwrap();
    assert!(
        spin.wait().is_ok(),
        "it returned early, and its answer stands"
    );
}

#[test]
fn dropping_the_worker_ends_it_without_waiting() {
    let dropped = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&dropped);
    let worker = start_worker(move |_| Flag(flag), Options::new()).unwrap();
    let (go, wait) = mpsc::channel::<()>();
    let (running, is_running) = mpsc::channel::<()>();
    let held = worker.send(move |_, _| {
        running.send(()).unwrap();
        wait.recv().unwrap();
    });
    is_running.recv().unwrap();
    let behind = worker.send(|_, _| ());
    drop(worker);
    assert_eq!(behind.wait().unwrap_err(), Ended::Dropped);
    assert!(
        !dropped.load(Ordering::SeqCst),
        "the running call still holds the state"
    );
    go.send(()).unwrap();
    assert!(held.wait().is_ok());
    let at = Instant::now();
    while !dropped.load(Ordering::SeqCst) {
        assert!(
            at.elapsed() < Duration::from_secs(10),
            "the state is dropped once the call ends"
        );
        thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn the_state_need_not_be_send() {
    fn shared<T: Send + Sync>(_: &T) {}
    let worker: Worker<Rc<RefCell<Vec<u8>>>> =
        start_worker(|_| Rc::new(RefCell::new(Vec::new())), Options::new()).unwrap();
    shared(&worker);
    let other = thread::scope(|scope| {
        scope
            .spawn(|| {
                worker.call(|state, _| {
                    state.borrow_mut().push(1);
                    Rc::strong_count(state)
                })
            })
            .join()
            .unwrap()
    });
    assert_eq!(other.unwrap().result, 1);
    assert_eq!(
        worker.call(|state, _| state.borrow().len()).unwrap().result,
        1
    );
}
