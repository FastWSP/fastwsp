//! `span`: offsets in three units, labelled intervals as a tiling, and intervals as a forest.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - SPAN-UNITS an offset converted among bytes, scalar values and UTF-16 units, exactly: [`Unit`], [`UnitIndex`], [`check_index`], [`MAX_MARKS`], implemented
//! - SPAN-COVER labelled intervals as the ordered partition into maximal runs, gaps included: [`Span`], [`Run`], [`Cover`], [`cover`], [`check_cover`], [`MAX_SPANS`], [`MAX_CELLS`], implemented
//! - SPAN-NEST whether intervals nest, with the forest or a crossing pair: [`Nesting`], [`Forest`], [`nest`], [`check_nesting`], implemented
//!
//! **Three units, one boundary.** A text is counted in bytes (UTF-8), in scalar values and in
//! UTF-16 units, and a place between two characters is the same place in all three. A character
//! of 1, 2, 3 or 4 bytes is one scalar value and 1, 1, 1 or 2 units, and its first byte says
//! which: that is all a [`UnitIndex`] reads. Nothing is encoded or decoded, and no table of any
//! script or language is held. An offset that falls inside a character is refused, with the two
//! boundaries beside it.
//!
//! **Intervals.** A [`Span`] is the half-open `[start, end)` with a label, in whatever unit the
//! caller counts. [`cover`] turns any intervals over a sequence into its one partition into
//! maximal runs of a constant set of labels, the gaps included, so every position lies in exactly
//! one run. [`nest`] says whether the intervals nest, any two of them being disjoint or one
//! inside the other (a family that the literature calls laminar), and gives the forest, or two
//! intervals that cross.
//!
//! **Each answer can be checked apart.** [`check_index`], [`check_cover`] and
//! [`check_nesting`] read the input and the answer, and nothing of the method that made it.
//! Each value has one byte form, written by `bytes`, named by `digest` (the SHA-256 of the bytes)
//! and read back by `read`, which accepts exactly what `bytes` writes. The form is this module's
//! own: a fixed head line of ASCII ended by one line feed, not padded, then little-endian fields,
//! every offset and count 8 bytes wide on every platform. It is not the padded head of `vec` and
//! `block`.

use crate::ground::text::{hex, sha256};
use crate::Error;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

/// The most marks a [`UnitIndex`] may hold, `2^20`: 24 MiB of marks.
pub const MAX_MARKS: usize = 1 << 20;

/// The most intervals one call of [`cover`] or [`nest`] may take, `2^22`.
pub const MAX_SPANS: usize = 1 << 22;

/// The most labels a [`Cover`] may hold, summed over its runs, `2^22`: 16 MiB of labels.
pub const MAX_CELLS: usize = 1 << 22;

const UNITS_HEADER: &str = "span-units 1\n";
const COVER_HEADER: &str = "span-cover 1\n";
const FOREST_HEADER: &str = "span-forest 1\n";
const CROSSING_HEADER: &str = "span-crossing 1\n";

const OP_UNIT: &str = "a unit of offsets";
const OP_INDEX: &str = "a unit index";
const OP_SPAN: &str = "a span";
const OP_COVER: &str = "a cover of spans";
const OP_NEST: &str = "a nesting of spans";
const OP_INDEX_READ: &str = "a unit index read from bytes";
const OP_COVER_READ: &str = "a cover read from bytes";
const OP_NEST_READ: &str = "a nesting read from bytes";

/// The parent of a root, in memory.
const ROOT: usize = usize::MAX;

fn refuse(operation: &'static str, reason: impl Into<String>) -> Error {
    Error::OutsideDomain {
        operation,
        reason: reason.into(),
    }
}

/// A whole number as its 8 bytes, little-endian.
fn put(out: &mut Vec<u8>, v: usize) {
    out.extend_from_slice(&(v as u64).to_le_bytes());
}

/// The fields of a byte form, read in order: each one whole, or the refusal that names it.
struct Fields<'a> {
    bytes: &'a [u8],
    at: usize,
    operation: &'static str,
}

impl<'a> Fields<'a> {
    fn open(bytes: &'a [u8], header: &str, operation: &'static str) -> Result<Self, Error> {
        if !bytes.starts_with(header.as_bytes()) {
            return Err(refuse(operation, format!("the header is not {header:?}")));
        }
        Ok(Self {
            bytes,
            at: header.len(),
            operation,
        })
    }

    fn take(&mut self, width: usize, field: &str) -> Result<&'a [u8], Error> {
        let end = self
            .at
            .checked_add(width)
            .filter(|&end| end <= self.bytes.len())
            .ok_or_else(|| refuse(self.operation, format!("the bytes end inside {field}")))?;
        let out = &self.bytes[self.at..end];
        self.at = end;
        Ok(out)
    }

    fn u64(&mut self, field: &str) -> Result<u64, Error> {
        let mut eight = [0u8; 8];
        eight.copy_from_slice(self.take(8, field)?);
        Ok(u64::from_le_bytes(eight))
    }

    fn u32(&mut self, field: &str) -> Result<u32, Error> {
        let mut four = [0u8; 4];
        four.copy_from_slice(self.take(4, field)?);
        Ok(u32::from_le_bytes(four))
    }

    /// A 64-bit field as a `usize`: past the platform's word it is refused, never wrapped.
    fn size(&mut self, field: &str) -> Result<usize, Error> {
        usize::try_from(self.u64(field)?).map_err(|_| Error::Overflow {
            operation: self.operation,
        })
    }

    fn close(&self) -> Result<(), Error> {
        if self.at != self.bytes.len() {
            return Err(refuse(
                self.operation,
                format!("{} bytes follow the last field", self.bytes.len() - self.at),
            ));
        }
        Ok(())
    }
}

// SPAN-UNITS

/// A unit an offset into a text is counted in (SPAN-UNITS): bytes of UTF-8, scalar values, or
/// UTF-16 units.
///
/// # Example
///
/// ```
/// use fastwsp::ground::span::Unit;
///
/// let names: Vec<&str> = Unit::ALL.iter().map(|unit| unit.name()).collect();
/// assert_eq!(names, ["byte", "scalar", "utf16"]);
/// assert_eq!(Unit::named("utf16")?, Unit::Utf16);
/// assert!(Unit::named("chars").is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Unit {
    /// A byte of the text's UTF-8.
    Byte,
    /// A Unicode scalar value, one a character.
    Scalar,
    /// A 16-bit unit of the text's UTF-16.
    Utf16,
}

impl crate::Choice for Unit {
    const OPERATION: &'static str = OP_UNIT;
    const ALL: &'static [Self] = Self::ALL;
    const WORDS: &'static [&'static str] = &["byte", "scalar", "utf16"];

    fn read(word: &str) -> Result<Self, crate::Error> {
        Unit::named(word)
    }
}

impl Unit {
    /// The units, in the order a boundary lists them: that order is fixed.
    pub const ALL: &[Unit] = &[Unit::Byte, Unit::Scalar, Unit::Utf16];

    /// The unit's name: `byte`, `scalar` or `utf16`.
    pub const fn name(self) -> &'static str {
        match self {
            Unit::Byte => "byte",
            Unit::Scalar => "scalar",
            Unit::Utf16 => "utf16",
        }
    }

    /// The unit of that name, the inverse of [`Unit::name`]. Refused with `OutsideDomain`: any
    /// other word.
    pub fn named(name: &str) -> Result<Unit, Error> {
        Unit::ALL
            .iter()
            .copied()
            .find(|unit| unit.name() == name)
            .ok_or_else(|| {
                refuse(
                    OP_UNIT,
                    format!("{name:?} is not a unit; the units are byte, scalar and utf16"),
                )
            })
    }

    /// Where a boundary holds this unit's count.
    const fn field(self) -> usize {
        match self {
            Unit::Byte => 0,
            Unit::Scalar => 1,
            Unit::Utf16 => 2,
        }
    }
}

/// A text's three lengths and a sparse set of marks (SPAN-UNITS), from which an offset in one
/// unit is converted to another without reading the text from its start.
///
/// A boundary is a place between two characters, with the bytes, scalar values and UTF-16 units
/// before it. Mark `k`, for `k` from 1 to `⌊bytes / stride⌋`, is the first boundary at or after
/// byte `k · stride`. A conversion finds the last mark at or before the offset by binary search
/// and reads the text from there, at most `stride + 8` bytes. The stride changes the speed and
/// the bytes of the index, never an answer. The index holds 24 bytes a mark beside the 56 of the
/// value itself, and no copy of the text: the text is handed in again with each question, and
/// must be the one the index was built from ([`check_index`] says whether it is).
///
/// # Example
///
/// ```
/// use fastwsp::ground::span::{Unit, UnitIndex};
///
/// let text = "aé€😀z"; // characters of 1, 2, 3, 4 and 1 bytes
/// let index = UnitIndex::new(text, 4)?;
/// let lengths: Vec<usize> = Unit::ALL.iter().map(|&unit| index.len(unit)).collect();
/// assert_eq!(lengths, [11, 5, 6]);
/// assert_eq!(index.convert(text, 10, Unit::Byte, Unit::Utf16)?, 5);
/// assert_eq!(index.convert(text, 3, Unit::Utf16, Unit::Byte)?, 6);
/// // Byte 8 is inside the fourth character: refused, and the boundaries beside it are given.
/// assert!(index.convert(text, 8, Unit::Byte, Unit::Scalar).is_err());
/// assert_eq!(index.neighbours(text, 8, Unit::Byte)?, (6, 10));
/// assert_eq!(UnitIndex::read(&index.bytes())?, index);
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitIndex {
    stride: usize,
    totals: [usize; 3],
    marks: Vec<[usize; 3]>,
}

impl UnitIndex {
    /// The index of `text` with a mark every `stride` bytes. Refused with `OutsideDomain`: a
    /// stride of 0, and more than [`MAX_MARKS`] marks (`⌊bytes / stride⌋`).
    pub fn new(text: &str, stride: usize) -> Result<UnitIndex, Error> {
        if stride == 0 {
            return Err(refuse(OP_INDEX, "a stride of 0"));
        }
        let m = text.len() / stride;
        if m > MAX_MARKS {
            return Err(refuse(
                OP_INDEX,
                format!(
                    "{m} marks, past MAX_MARKS, {MAX_MARKS}: {} bytes at a stride of {stride}",
                    text.len()
                ),
            ));
        }
        let mut marks = Vec::new();
        marks.try_reserve_exact(m).map_err(|_| Error::Overflow {
            operation: OP_INDEX,
        })?;
        let mut at = [0usize; 3];
        for c in text.chars() {
            at = [at[0] + c.len_utf8(), at[1] + 1, at[2] + c.len_utf16()];
            while marks.len() < m && (marks.len() + 1) * stride <= at[0] {
                marks.push(at);
            }
        }
        Ok(UnitIndex {
            stride,
            totals: at,
            marks,
        })
    }

    /// The stride it was built with.
    pub fn stride(&self) -> usize {
        self.stride
    }

    /// The text's length in `unit`.
    pub fn len(&self, unit: Unit) -> usize {
        self.totals[unit.field()]
    }

    /// How many marks it holds, `⌊bytes / stride⌋`.
    pub fn marks(&self) -> usize {
        self.marks.len()
    }

    /// The boundaries beside `offset`: the last at or before it and the first at or after it,
    /// the same one when the offset is a boundary.
    fn locate(
        &self,
        text: &str,
        offset: usize,
        unit: Unit,
    ) -> Result<([usize; 3], [usize; 3]), Error> {
        let f = unit.field();
        if text.len() != self.totals[0] {
            return Err(refuse(
                OP_INDEX,
                format!(
                    "the text has {} bytes and the index was built from {}",
                    text.len(),
                    self.totals[0]
                ),
            ));
        }
        if offset > self.totals[f] {
            return Err(refuse(
                OP_INDEX,
                format!(
                    "{} offset {offset} is past the end, {}",
                    unit.name(),
                    self.totals[f]
                ),
            ));
        }
        let misfit = || refuse(OP_INDEX, "the index was not built from this text");
        let before = self.marks.partition_point(|mark| mark[f] <= offset);
        let mut at = match before.checked_sub(1) {
            Some(k) => self.marks[k],
            None => [0; 3],
        };
        if at[f] == offset {
            return Ok((at, at));
        }
        for c in text.get(at[0]..).ok_or_else(misfit)?.chars() {
            let next = [at[0] + c.len_utf8(), at[1] + 1, at[2] + c.len_utf16()];
            if next[f] > offset {
                return Ok((at, next));
            }
            at = next;
            if at[f] == offset {
                return Ok((at, at));
            }
        }
        Err(misfit())
    }

    /// The offset `offset`, counted in `from`, as counted in `to`: the same boundary of `text`,
    /// which must be the text the index was built from.
    ///
    /// Refused with `OutsideDomain`: an offset past the end; an offset inside a character (a
    /// byte offset that is not at the start of one, or a UTF-16 offset between the two units of
    /// one), the reason giving the two boundaries beside it, and that also where `from` and `to`
    /// are the same unit; a text of another length in bytes; and a text the marks are found not to
    /// fit while it is read. Any other text is the caller's to vouch for, with [`check_index`]: a
    /// text of the same length in bytes that the index was not built from may be answered for the
    /// text the index was built from.
    pub fn convert(&self, text: &str, offset: usize, from: Unit, to: Unit) -> Result<usize, Error> {
        let (lo, hi) = self.locate(text, offset, from)?;
        if lo != hi {
            let f = from.field();
            return Err(refuse(
                OP_INDEX,
                format!(
                    "{} offset {offset} is inside a character; the boundaries beside it are {} and {}",
                    from.name(),
                    lo[f],
                    hi[f]
                ),
            ));
        }
        Ok(lo[to.field()])
    }

    /// The boundaries beside `offset`, in `unit`: the last at or before it and the first at or
    /// after it, so `(offset, offset)` for a boundary. Refused as [`UnitIndex::convert`] is,
    /// except that an offset inside a character is answered.
    pub fn neighbours(
        &self,
        text: &str,
        offset: usize,
        unit: Unit,
    ) -> Result<(usize, usize), Error> {
        let (lo, hi) = self.locate(text, offset, unit)?;
        Ok((lo[unit.field()], hi[unit.field()]))
    }

    /// The bytes, `53 + 24 · marks` of them: the line `span-units 1`, then the stride, the three
    /// lengths (bytes, scalar values, UTF-16 units) and the number of marks, then each mark's
    /// three offsets in that order, every number 8 bytes, little-endian.
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(53 + 24 * self.marks.len());
        out.extend_from_slice(UNITS_HEADER.as_bytes());
        put(&mut out, self.stride);
        for v in self.totals {
            put(&mut out, v);
        }
        put(&mut out, self.marks.len());
        for v in self.marks.iter().flatten() {
            put(&mut out, *v);
        }
        out
    }

    /// The SHA-256 of [`UnitIndex::bytes`], in lowercase hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }

    /// The index whose bytes these are. It reads structure, not truth: whether the index is the
    /// index of a text is [`check_index`]'s question.
    ///
    /// Refused with `OutsideDomain`, the reason naming the field: bytes [`UnitIndex::bytes`] would not write
    /// (another header or length, a stride of 0, lengths that are not scalars ≤ UTF-16 units ≤
    /// bytes, a number of marks that is not `⌊bytes / stride⌋` or is past [`MAX_MARKS`], a mark
    /// that falls below the one before it or lies past a length). Refused with `Overflow`: a
    /// number past the platform's `usize`.
    pub fn read(bytes: &[u8]) -> Result<UnitIndex, Error> {
        let mut f = Fields::open(bytes, UNITS_HEADER, OP_INDEX_READ)?;
        let stride = f.size("the stride")?;
        let totals = [
            f.size("the length in bytes")?,
            f.size("the length in scalar values")?,
            f.size("the length in UTF-16 units")?,
        ];
        let m = f.size("the number of marks")?;
        if stride == 0 {
            return Err(refuse(OP_INDEX_READ, "the stride is 0"));
        }
        if totals[1] > totals[2] || totals[2] > totals[0] {
            return Err(refuse(
                OP_INDEX_READ,
                format!(
                    "the lengths {}, {} and {} are not scalars <= utf16 <= bytes",
                    totals[0], totals[1], totals[2]
                ),
            ));
        }
        if m != totals[0] / stride || m > MAX_MARKS {
            return Err(refuse(OP_INDEX_READ, format!(
                "{m} marks, where {} bytes at a stride of {stride} take {} and at most {MAX_MARKS} are held",
                totals[0],
                totals[0] / stride
            )));
        }
        if bytes.len() != 53 + 24 * m {
            return Err(refuse(
                OP_INDEX_READ,
                format!(
                    "{} bytes, where {m} marks take {}",
                    bytes.len(),
                    53 + 24 * m
                ),
            ));
        }
        let mut marks: Vec<[usize; 3]> = Vec::with_capacity(m);
        for k in 1..=m {
            let mark = [f.size("a mark")?, f.size("a mark")?, f.size("a mark")?];
            let last = marks.last().copied().unwrap_or([0; 3]);
            if (0..3).any(|i| mark[i] < last[i] || mark[i] > totals[i]) {
                return Err(refuse(
                    OP_INDEX_READ,
                    format!("mark {k} falls below the mark before it or lies past a length"),
                ));
            }
            marks.push(mark);
        }
        f.close()?;
        Ok(UnitIndex {
            stride,
            totals,
            marks,
        })
    }
}

/// Whether `index` is the index of `text` (SPAN-UNITS): its three lengths, its number of marks,
/// and each mark the first boundary at or after its byte.
///
/// It reads the text's bytes once, classing each by its top bits (a byte `10xxxxxx` starts no
/// character; a first byte `11110xxx` is two UTF-16 units, any other first byte one), and calls
/// nothing that built the index. It allocates nothing.
///
/// # Example
///
/// ```
/// use fastwsp::ground::span::{check_index, UnitIndex};
///
/// let index = UnitIndex::new("aé€😀z", 4)?;
/// assert!(check_index("aé€😀z", &index));
/// // Another text of the same 11 bytes: its boundaries differ.
/// assert!(!check_index("😀€éaz", &index));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn check_index(text: &str, index: &UnitIndex) -> bool {
    let bytes = text.as_bytes();
    if index.stride == 0 || index.marks.len() != bytes.len() / index.stride {
        return false;
    }
    let (mut scalars, mut units, mut k) = (0usize, 0usize, 0usize);
    // At a boundary, every mark due at or before its byte must be this boundary.
    let mut due = |byte: usize, scalars: usize, units: usize| -> bool {
        while k < index.marks.len()
            && (k + 1)
                .checked_mul(index.stride)
                .is_some_and(|target| target <= byte)
        {
            if index.marks[k] != [byte, scalars, units] {
                return false;
            }
            k += 1;
        }
        true
    };
    for (at, &byte) in bytes.iter().enumerate() {
        if byte & 0xC0 == 0x80 {
            continue;
        }
        if !due(at, scalars, units) {
            return false;
        }
        scalars += 1;
        units += if byte >= 0xF0 { 2 } else { 1 };
    }
    due(bytes.len(), scalars, units) && index.totals == [bytes.len(), scalars, units]
}

// SPAN-COVER

/// A labelled interval (SPAN-COVER): the half-open `[start, end)`, which contains position `p`
/// when `start ≤ p < end`, and a label, a number whose meaning is the caller's.
///
/// # Example
///
/// ```
/// use fastwsp::ground::span::Span;
///
/// let span = Span::new(2, 6, 7)?;
/// assert_eq!((span.start(), span.end(), span.label()), (2, 6, 7));
/// assert!(!span.is_empty() && Span::new(3, 3, 0)?.is_empty());
/// assert!(Span::new(5, 4, 0).is_err()); // it would end before it starts
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Span {
    start: usize,
    end: usize,
    label: u32,
}

impl Span {
    /// The interval `[start, end)` with `label`. Refused with `OutsideDomain`: a start past the
    /// end.
    pub fn new(start: usize, end: usize, label: u32) -> Result<Span, Error> {
        if start > end {
            return Err(refuse(
                OP_SPAN,
                format!("the start {start} is past the end {end}"),
            ));
        }
        Ok(Span { start, end, label })
    }

    /// Where it starts: the first position it contains, unless it is empty.
    pub const fn start(&self) -> usize {
        self.start
    }

    /// Where it ends: the first position past it.
    pub const fn end(&self) -> usize {
        self.end
    }

    /// Its label.
    pub const fn label(&self) -> u32 {
        self.label
    }

    /// Whether it contains no position, `start == end`.
    pub const fn is_empty(&self) -> bool {
        self.start == self.end
    }
}

/// One run of a [`Cover`] (SPAN-COVER): the positions `[start, end)`, never empty, and the
/// labels every one of them carries, strictly increasing, none for a gap.
///
/// # Example
///
/// ```
/// use fastwsp::ground::span::{cover, Span};
///
/// let cover = cover(8, &[Span::new(2, 6, 7)?])?;
/// let run = cover.run(1).expect("the second of three runs");
/// assert_eq!((run.start(), run.end(), run.labels()), (2, 6, &[7][..]));
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run<'a> {
    start: usize,
    end: usize,
    labels: &'a [u32],
}

impl<'a> Run<'a> {
    /// The first position of the run.
    pub const fn start(&self) -> usize {
        self.start
    }

    /// The first position past the run.
    pub const fn end(&self) -> usize {
        self.end
    }

    /// The labels at every position of the run, strictly increasing; empty for a gap.
    pub const fn labels(&self) -> &'a [u32] {
        self.labels
    }
}

/// A sequence cut into maximal runs of a constant set of labels (SPAN-COVER), as [`cover`] gives
/// it: the runs are not empty, the first starts at 0, each starts where the one before ends, the
/// last ends at the length, and two runs in a row never carry the same labels. So every position
/// lies in exactly one run, and the pieces of a byte sequence, joined, are the sequence.
///
/// It holds `16 · runs + 8 + 4 · labels` bytes in three flat arrays: where each run ends,
/// where each run's labels begin with one place more for where the last run's end, and the
/// labels.
///
/// # Example
///
/// ```
/// use fastwsp::ground::span::{cover, Cover, Span};
///
/// let spans = [Span::new(2, 6, 7)?, Span::new(4, 9, 3)?, Span::new(6, 9, 7)?];
/// let cover = cover(12, &spans)?;
/// let runs: Vec<_> = cover.runs().map(|r| (r.start(), r.end(), r.labels().to_vec())).collect();
/// // The two intervals labelled 7 meet at 6, and positions 4 to 8 carry {3, 7} throughout.
/// assert_eq!(runs, [(0, 2, vec![]), (2, 4, vec![7]), (4, 9, vec![3, 7]), (9, 12, vec![])]);
/// assert_eq!((cover.len(), cover.count()), (12, 4));
/// assert_eq!(Cover::read(&cover.bytes())?, cover);
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cover {
    len: usize,
    /// Where each run ends; a run starts where the one before it ends, the first at 0.
    ends: Vec<usize>,
    /// Where each run's labels begin in `labels`, and after the last run, where they end.
    firsts: Vec<usize>,
    labels: Vec<u32>,
}

#[allow(clippy::len_without_is_empty)]
impl Cover {
    fn empty(len: usize) -> Cover {
        Cover {
            len,
            ends: Vec::new(),
            firsts: vec![0],
            labels: Vec::new(),
        }
    }

    /// The labels of the run that begins at `firsts[i]`.
    fn labels_of(&self, i: usize) -> &[u32] {
        &self.labels[self.firsts[i]..self.firsts[i + 1]]
    }

    fn run_at(&self, i: usize) -> Run<'_> {
        Run {
            start: if i == 0 { 0 } else { self.ends[i - 1] },
            end: self.ends[i],
            labels: self.labels_of(i),
        }
    }

    /// The length of the sequence covered.
    pub fn len(&self) -> usize {
        self.len
    }

    /// How many runs it has: none for a sequence of length 0.
    pub fn count(&self) -> usize {
        self.ends.len()
    }

    /// Run `i`, in order from 0, or `None` past the last.
    pub fn run(&self, i: usize) -> Option<Run<'_>> {
        (i < self.count()).then(|| self.run_at(i))
    }

    /// The runs, in order.
    pub fn runs(&self) -> impl ExactSizeIterator<Item = Run<'_>> + '_ {
        (0..self.count()).map(|i| self.run_at(i))
    }

    /// The bytes: the line `span-cover 1`, the length and the number of runs, then each run's
    /// start, end and number of labels, 8 bytes each, and its labels, 4 bytes each, increasing;
    /// every number little-endian.
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(29 + 24 * self.count() + 4 * self.labels.len());
        out.extend_from_slice(COVER_HEADER.as_bytes());
        put(&mut out, self.len);
        put(&mut out, self.count());
        for run in self.runs() {
            put(&mut out, run.start);
            put(&mut out, run.end);
            put(&mut out, run.labels.len());
            for label in run.labels {
                out.extend_from_slice(&label.to_le_bytes());
            }
        }
        out
    }

    /// The SHA-256 of [`Cover::bytes`], in lowercase hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }

    /// The cover whose bytes these are. It reads structure, not truth: whether the cover is the
    /// cover of some intervals is [`check_cover`]'s question.
    ///
    /// Refused with `OutsideDomain`, the reason naming the field: bytes [`Cover::bytes`] would not write
    /// (another header or length, a run that is empty, does not start where the one before it
    /// ends or passes the length, labels that do not strictly increase, two runs in a row with
    /// the same labels, more than [`MAX_CELLS`] labels, runs that do not end at the length).
    /// Refused with `Overflow`: a number past the platform's `usize`.
    pub fn read(bytes: &[u8]) -> Result<Cover, Error> {
        let mut f = Fields::open(bytes, COVER_HEADER, OP_COVER_READ)?;
        let len = f.size("the length")?;
        let runs = f.size("the number of runs")?;
        let mut out = Cover::empty(len);
        let mut at = 0;
        for i in 0..runs {
            let start = f.size("a run's start")?;
            let end = f.size("a run's end")?;
            let labels = f.size("a run's number of labels")?;
            if start != at || end <= start || end > len {
                return Err(refuse(OP_COVER_READ, format!(
                    "run {i} is [{start}, {end}), where a run that is not empty is due from {at} within {len}"
                )));
            }
            if labels > MAX_CELLS - out.labels.len() {
                return Err(refuse(
                    OP_COVER_READ,
                    format!("more than MAX_CELLS, {MAX_CELLS}, labels over the runs"),
                ));
            }
            let from = out.labels.len();
            for _ in 0..labels {
                let label = f.u32("a label")?;
                if out.labels.len() > from && out.labels[out.labels.len() - 1] >= label {
                    return Err(refuse(
                        OP_COVER_READ,
                        format!("the labels of run {i} do not strictly increase"),
                    ));
                }
                out.labels.push(label);
            }
            if i > 0 && out.labels_of(i - 1) == &out.labels[from..] {
                return Err(refuse(
                    OP_COVER_READ,
                    format!("run {i} carries the labels of the run before it"),
                ));
            }
            out.ends.push(end);
            out.firsts.push(out.labels.len());
            at = end;
        }
        if at != len {
            return Err(refuse(
                OP_COVER_READ,
                format!("the runs end at {at}, where the length is {len}"),
            ));
        }
        f.close()?;
        Ok(out)
    }

    /// Ends a run at `end` with the labels now open, or lengthens the run before it when that
    /// one carries the same labels: `same` says whether it does.
    fn push(&mut self, end: usize, open: &BTreeMap<u32, usize>, same: bool) -> Result<(), Error> {
        let runs = self.count();
        if runs > 0 && same {
            self.ends[runs - 1] = end;
            return Ok(());
        }
        if open.len() > MAX_CELLS - self.labels.len() {
            return Err(refuse(
                OP_COVER,
                format!("more than MAX_CELLS, {MAX_CELLS}, labels over the runs"),
            ));
        }
        self.labels.extend(open.keys());
        self.ends.push(end);
        self.firsts.push(self.labels.len());
        Ok(())
    }
}

/// The cover of a sequence of length `len` by labelled intervals (SPAN-COVER): its one partition
/// into maximal runs, each with the set of labels of the intervals that contain its positions,
/// the gaps as runs with no label.
///
/// The intervals may overlap, repeat and come in any order, and none of that changes the answer;
/// an empty interval within the sequence changes nothing. Two intervals of one label that meet
/// or overlap make one run: a caller who needs them kept apart gives them different labels.
/// There are at most `2n + 1` runs for `n` intervals. The ends are sorted and passed once, and
/// the labels open are read only where a run is written, so the cost beyond the sort grows with
/// the labels written and not with the labels open at each end. The peak is `32 · n` bytes for
/// the sorted ends, 48 for each label open at once, at most `56 + 20 · t` for `t` labels that
/// open or close at one position, and the cover while it grows, at most three times what it
/// holds at the end; what stays is the cover alone.
///
/// Refused with `OutsideDomain`: more than [`MAX_SPANS`] intervals; an interval that ends past
/// `len`, empty or not; and more than [`MAX_CELLS`] labels summed over the runs, as soon as the
/// running total would pass it.
///
/// # Example
///
/// ```
/// use fastwsp::ground::span::{cover, check_cover, Span};
///
/// let spans = [Span::new(0, 2, 1)?, Span::new(2, 4, 1)?];
/// let one = cover(4, &spans)?; // the same label on both sides of 2: one run
/// assert_eq!((one.count(), one.run(0).map(|r| r.labels().to_vec())), (1, Some(vec![1])));
/// assert!(check_cover(4, &spans, &one));
/// assert_eq!(cover(5, &[])?.count(), 1); // one gap, the whole
/// assert!(cover(3, &[Span::new(0, 4, 0)?]).is_err()); // it ends past the sequence
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn cover(len: usize, spans: &[Span]) -> Result<Cover, Error> {
    if spans.len() > MAX_SPANS {
        return Err(refuse(
            OP_COVER,
            format!("{} intervals, past MAX_SPANS, {MAX_SPANS}", spans.len()),
        ));
    }
    let mut ends: Vec<(usize, bool, u32)> = Vec::new();
    ends.try_reserve_exact(2 * spans.len())
        .map_err(|_| Error::Overflow {
            operation: OP_COVER,
        })?;
    for (i, span) in spans.iter().enumerate() {
        if span.end > len {
            return Err(refuse(
                OP_COVER,
                format!("interval {i} ends at {}, past the length {len}", span.end),
            ));
        }
        if !span.is_empty() {
            ends.push((span.start, true, span.label));
            ends.push((span.end, false, span.label));
        }
    }
    ends.sort_unstable();
    let mut out = Cover::empty(len);
    // How many intervals of each label are open at the position reached.
    let mut open: BTreeMap<u32, usize> = BTreeMap::new();
    // The labels that have come into the open set or left it an odd number of times since the
    // last run was ended: with none, the set is the one that run carries, and no set is compared.
    let mut turned: BTreeSet<u32> = BTreeSet::new();
    let mut at = 0;
    for &(position, opens, label) in &ends {
        if position > at {
            out.push(position, &open, turned.is_empty())?;
            turned.clear();
            at = position;
        }
        let turns = if opens {
            let count = open.entry(label).or_insert(0);
            *count += 1;
            *count == 1
        } else if let Some(count) = open.get_mut(&label) {
            *count -= 1;
            let closed = *count == 0;
            if closed {
                open.remove(&label);
            }
            closed
        } else {
            false
        };
        if turns && !turned.remove(&label) {
            turned.insert(label);
        }
    }
    if len > at {
        out.push(len, &open, turned.is_empty())?;
    }
    out.ends.shrink_to_fit();
    out.firsts.shrink_to_fit();
    out.labels.shrink_to_fit();
    Ok(out)
}

/// Whether `cover` is the cover of a sequence of length `len` by `spans` (SPAN-COVER).
///
/// It builds, for each label, the union of that label's intervals by sorting and merging, apart
/// from the sweep that made the cover, and tests in this order: that each run's labels strictly
/// increase and each run lies inside one interval of the union of every label it carries; that
/// the runs tile the sequence; that the runs carrying a label fill that label's union exactly;
/// and that two runs in a row differ in their labels. A partition into maximal runs of a
/// constant set is unique, so these hold of one cover only.
///
/// It answers false wherever [`cover`] would refuse the input: an interval that ends past
/// `len`, and more than [`MAX_SPANS`] intervals. While it runs it takes at most 56 bytes an
/// interval: the intervals sorted by label, their unions, and a count for each union.
///
/// # Example
///
/// ```
/// use fastwsp::ground::span::{cover, check_cover, Span};
///
/// let spans = [Span::new(2, 6, 7)?, Span::new(4, 9, 3)?];
/// let true_one = cover(12, &spans)?;
/// assert!(check_cover(12, &spans, &true_one));
/// // The cover of other intervals, or of another length, is refused.
/// assert!(!check_cover(12, &spans[..1], &true_one));
/// assert!(!check_cover(13, &spans, &true_one));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn check_cover(len: usize, spans: &[Span], cover: &Cover) -> bool {
    if cover.len != len || spans.len() > MAX_SPANS || spans.iter().any(|span| span.end > len) {
        return false;
    }
    // The union of each label's intervals: (label, start, end), sorted, the ones that meet joined.
    let mut given: Vec<(u32, usize, usize)> = Vec::with_capacity(spans.len());
    given.extend(
        spans
            .iter()
            .filter(|span| span.start < span.end)
            .map(|span| (span.label, span.start, span.end)),
    );
    given.sort_unstable();
    let mut union: Vec<(u32, usize, usize)> = Vec::with_capacity(given.len());
    for (label, start, end) in given {
        match union.last_mut() {
            Some(last) if last.0 == label && start <= last.2 => last.2 = last.2.max(end),
            _ => union.push((label, start, end)),
        }
    }
    // The interval of the union of `label` that `[start, end)` lies inside, if there is one.
    let inside = |label: u32, start: usize, end: usize| -> Option<usize> {
        let i = union
            .partition_point(|&(l, s, _)| (l, s) <= (label, start))
            .checked_sub(1)?;
        (union[i].0 == label && end <= union[i].2).then_some(i)
    };
    for run in cover.runs() {
        let increasing = run.labels.windows(2).all(|pair| pair[0] < pair[1]);
        let member = |&label: &u32| inside(label, run.start, run.end).is_some();
        if run.start >= run.end || !increasing || !run.labels.iter().all(member) {
            return false;
        }
    }
    let mut filled = vec![0usize; union.len()];
    let (mut at, mut before) = (0usize, None);
    for run in cover.runs() {
        if run.start != at || before == Some(run.labels) {
            return false;
        }
        (at, before) = (run.end, Some(run.labels));
        for &label in run.labels {
            match inside(label, run.start, run.end) {
                Some(i) => filled[i] += run.end - run.start,
                None => return false,
            }
        }
    }
    at == len
        && union
            .iter()
            .zip(&filled)
            .all(|(&(_, start, end), &filled)| filled == end - start)
}

// SPAN-NEST

/// What [`nest`] finds (SPAN-NEST): the intervals nest, and here is the forest; or two of them
/// cross, and here they are.
///
/// # Example
///
/// ```
/// use fastwsp::ground::span::{nest, Nesting, Span};
///
/// let nested = nest(&[Span::new(0, 10, 1)?, Span::new(2, 5, 2)?])?;
/// assert_eq!(nested.forest().and_then(|forest| forest.parent(1)), Some(0));
/// let crossed = nest(&[Span::new(0, 5, 1)?, Span::new(3, 8, 2)?])?;
/// assert_eq!(crossed.crossing(), Some((0, 1)));
/// assert_eq!(Nesting::read(&crossed.bytes())?, crossed);
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Nesting {
    /// Any two of the intervals are disjoint, or one lies inside the other.
    Laminar(Forest),
    /// Two intervals cross: `spans[first].start < spans[second].start < spans[first].end <
    /// spans[second].end`.
    Crossing {
        /// The index of the interval that starts first.
        first: usize,
        /// The index of the interval that starts inside it and ends past it.
        second: usize,
    },
}

impl Nesting {
    /// The forest, when the intervals nest.
    pub const fn forest(&self) -> Option<&Forest> {
        match self {
            Nesting::Laminar(forest) => Some(forest),
            Nesting::Crossing { .. } => None,
        }
    }

    /// The crossing pair `(first, second)`, when two intervals cross.
    pub const fn crossing(&self) -> Option<(usize, usize)> {
        match self {
            Nesting::Laminar(_) => None,
            Nesting::Crossing { first, second } => Some((*first, *second)),
        }
    }

    /// The bytes. A forest: the line `span-forest 1`, the number of intervals, then each
    /// interval in the order given, its start and end (8 bytes each), its label (4) and its
    /// parent's index (8; `2^64 − 1` for a root). A crossing: the line `span-crossing 1`, then
    /// the two indices, 8 bytes each. Every number little-endian.
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        match self {
            Nesting::Crossing { first, second } => {
                out.extend_from_slice(CROSSING_HEADER.as_bytes());
                put(&mut out, *first);
                put(&mut out, *second);
            }
            Nesting::Laminar(forest) => {
                out.reserve(22 + 28 * forest.len());
                out.extend_from_slice(FOREST_HEADER.as_bytes());
                put(&mut out, forest.len());
                for (span, &parent) in forest.spans.iter().zip(&forest.parents) {
                    put(&mut out, span.start);
                    put(&mut out, span.end);
                    out.extend_from_slice(&span.label.to_le_bytes());
                    let parent = if parent == ROOT {
                        u64::MAX
                    } else {
                        parent as u64
                    };
                    out.extend_from_slice(&parent.to_le_bytes());
                }
            }
        }
        out
    }

    /// The SHA-256 of [`Nesting::bytes`], in lowercase hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }

    /// The nesting whose bytes these are. It reads structure, not truth: whether it is the
    /// nesting of some intervals is [`check_nesting`]'s question.
    ///
    /// Refused with `OutsideDomain`, the reason naming the field: bytes [`Nesting::bytes`] would not write
    /// (another header or length, more than [`MAX_SPANS`] intervals, an interval that is empty
    /// or ends before it starts, a parent that is neither an index below the number of intervals
    /// nor `2^64 − 1`, an interval that is its own ancestor). Refused with `Overflow`: a number
    /// past the platform's `usize`.
    pub fn read(bytes: &[u8]) -> Result<Nesting, Error> {
        if bytes.starts_with(CROSSING_HEADER.as_bytes()) {
            let mut f = Fields::open(bytes, CROSSING_HEADER, OP_NEST_READ)?;
            let first = f.size("the first index")?;
            let second = f.size("the second index")?;
            f.close()?;
            return Ok(Nesting::Crossing { first, second });
        }
        let mut f = Fields::open(bytes, FOREST_HEADER, OP_NEST_READ)?;
        let n = f.size("the number of intervals")?;
        if n > MAX_SPANS {
            return Err(refuse(
                OP_NEST_READ,
                format!("{n} intervals, past MAX_SPANS, {MAX_SPANS}"),
            ));
        }
        if bytes.len() != 22 + 28 * n {
            return Err(refuse(
                OP_NEST_READ,
                format!(
                    "{} bytes, where {n} intervals take {}",
                    bytes.len(),
                    22 + 28 * n
                ),
            ));
        }
        let (mut spans, mut parents) = (Vec::with_capacity(n), Vec::with_capacity(n));
        for i in 0..n {
            let start = f.size("an interval's start")?;
            let end = f.size("an interval's end")?;
            let label = f.u32("an interval's label")?;
            let parent = f.u64("an interval's parent")?;
            if start >= end {
                return Err(refuse(
                    OP_NEST_READ,
                    format!("interval {i} is [{start}, {end}), empty or ending before it starts"),
                ));
            }
            let parent = match usize::try_from(parent) {
                _ if parent == u64::MAX => ROOT,
                Ok(index) if index < n => index,
                _ => {
                    return Err(refuse(
                        OP_NEST_READ,
                        format!("the parent of interval {i} is {parent}, not an index below {n}"),
                    ))
                }
            };
            spans.push(Span { start, end, label });
            parents.push(parent);
        }
        f.close()?;
        let depths = depths_of(&parents)
            .ok_or_else(|| refuse(OP_NEST_READ, "an interval is its own ancestor"))?;
        let order = canonical(&spans);
        Ok(Nesting::Laminar(Forest {
            spans,
            order,
            parents,
            depths,
        }))
    }
}

/// The canonical order of intervals: by start ascending, then end descending, then as given.
fn canonical(spans: &[Span]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..spans.len()).collect();
    order.sort_unstable_by(|&a, &b| {
        (spans[a].start, spans[b].end, a).cmp(&(spans[b].start, spans[a].end, b))
    });
    order
}

/// How many ancestors each interval has, or `None` where one is its own ancestor.
fn depths_of(parents: &[usize]) -> Option<Vec<usize>> {
    const UNKNOWN: usize = usize::MAX;
    let mut depths = vec![UNKNOWN; parents.len()];
    let mut path = Vec::new();
    for i in 0..parents.len() {
        // Climb from `i` to a root or to an interval whose depth is known, then come back down.
        let mut at = i;
        let mut next = loop {
            if depths[at] != UNKNOWN {
                break depths[at] + 1;
            }
            if parents[at] == ROOT {
                depths[at] = 0;
                break 1;
            }
            path.push(at);
            if path.len() > parents.len() {
                return None;
            }
            at = parents[at];
        };
        while let Some(below) = path.pop() {
            depths[below] = next;
            next += 1;
        }
    }
    Some(depths)
}

/// Intervals that nest, as a forest (SPAN-NEST): each interval's parent is the innermost of the
/// intervals that contain it, and an interval no other contains is a root. Of two equal
/// intervals the one given later is the inner: that order is fixed, and it is the only choice
/// the forest makes.
///
/// It holds the intervals as given, since [`Forest::innermost`] reads them: 48 bytes an
/// interval in all, with the canonical order (by start, then the longer first, then as given),
/// the parents and the depths.
///
/// # Example
///
/// ```
/// use fastwsp::ground::span::{nest, Span};
///
/// let spans = [Span::new(0, 10, 1)?, Span::new(2, 5, 2)?, Span::new(2, 5, 3)?, Span::new(12, 14, 1)?];
/// let nesting = nest(&spans)?;
/// let forest = nesting.forest().expect("they nest");
/// // Interval 2 equals interval 1 and was given later, so it is the inner.
/// assert_eq!((0..4).map(|i| forest.parent(i)).collect::<Vec<_>>(), [None, Some(0), Some(1), None]);
/// assert_eq!((0..4).map(|i| forest.depth(i)).collect::<Vec<_>>(), [Some(0), Some(1), Some(2), Some(0)]);
/// assert_eq!((forest.chain(4), forest.innermost(4)), (vec![0, 1, 2], Some(2)));
/// assert_eq!((forest.chain(11), forest.innermost(11)), (vec![], None));
/// assert_eq!((forest.len(), forest.is_empty(), forest.span(3)), (4, false, Some(spans[3])));
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Forest {
    spans: Vec<Span>,
    order: Vec<usize>,
    parents: Vec<usize>,
    depths: Vec<usize>,
}

impl Forest {
    /// How many intervals it holds.
    pub fn len(&self) -> usize {
        self.spans.len()
    }

    /// Whether it holds none.
    pub fn is_empty(&self) -> bool {
        self.spans.is_empty()
    }

    /// Interval `i`, as it was given, or `None` for `i` not below [`Forest::len`].
    pub fn span(&self, i: usize) -> Option<Span> {
        self.spans.get(i).copied()
    }

    /// The index of the innermost interval that contains interval `i`; `None` for a root, and
    /// for `i` not below [`Forest::len`].
    pub fn parent(&self, i: usize) -> Option<usize> {
        self.parents
            .get(i)
            .copied()
            .filter(|&parent| parent != ROOT)
    }

    /// How many intervals contain interval `i`, 0 for a root; `None` for `i` not below
    /// [`Forest::len`].
    pub fn depth(&self, i: usize) -> Option<usize> {
        self.depths.get(i).copied()
    }

    /// The index of the innermost interval that contains `position`, or `None` where none does.
    /// It takes the last interval in canonical order that starts at or before the position, and
    /// climbs from it until one contains the position.
    pub fn innermost(&self, position: usize) -> Option<usize> {
        let before = self
            .order
            .partition_point(|&i| self.spans[i].start <= position);
        let mut at = self.order[before.checked_sub(1)?];
        loop {
            if self.spans[at].start <= position && position < self.spans[at].end {
                return Some(at);
            }
            at = self.parent(at)?;
        }
    }

    /// Every interval that contains `position`, outermost first: a root, then each one's child,
    /// down to [`Forest::innermost`]. Empty where no interval contains it.
    pub fn chain(&self, position: usize) -> Vec<usize> {
        let mut chain = Vec::new();
        let mut at = self.innermost(position);
        while let Some(i) = at {
            chain.push(i);
            at = self.parent(i);
        }
        chain.reverse();
        chain
    }
}

/// Whether intervals nest (SPAN-NEST): the forest, when any two of them are disjoint or one
/// lies inside the other; otherwise two that cross.
///
/// Two intervals cross when the first starts before the second, the second starts inside the
/// first, and the first ends before the second does. Two that only touch (`[0, 5)` and `[5, 8)`)
/// do not cross and neither contains the other; two with one end in common nest. The intervals
/// are taken in canonical order (by start, then the longer first, then as given) against a
/// stack of those still open. The pair reported is fixed: `second` is the first interval in
/// that order that another crosses from the left, and `first` the last in that order of those
/// that do. Peak: 56 bytes an interval, of which the forest keeps 48 and the stack was 8.
///
/// Refused with `OutsideDomain`: more than [`MAX_SPANS`] intervals, and an empty interval, which
/// contains no position and has no place in a nesting, the reason naming its index.
///
/// # Example
///
/// ```
/// use fastwsp::ground::span::{nest, check_nesting, Span};
///
/// let touching = [Span::new(0, 5, 0)?, Span::new(5, 8, 0)?];
/// let nesting = nest(&touching)?;
/// assert!(nesting.forest().is_some_and(|f| f.parent(0).is_none() && f.parent(1).is_none()));
/// assert!(check_nesting(&touching, &nesting));
/// let crossing = [Span::new(0, 4, 0)?, Span::new(2, 6, 0)?, Span::new(5, 9, 0)?, Span::new(1, 3, 0)?];
/// assert_eq!(nest(&crossing)?.crossing(), Some((3, 1)));
/// assert!(nest(&[Span::new(3, 3, 0)?]).is_err()); // an empty interval
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn nest(spans: &[Span]) -> Result<Nesting, Error> {
    if spans.len() > MAX_SPANS {
        return Err(refuse(
            OP_NEST,
            format!("{} intervals, past MAX_SPANS, {MAX_SPANS}", spans.len()),
        ));
    }
    if let Some(i) = spans.iter().position(Span::is_empty) {
        return Err(refuse(
            OP_NEST,
            format!("interval {i} is empty: it contains no position and has no place in a nesting"),
        ));
    }
    let order = canonical(spans);
    let mut parents = vec![ROOT; spans.len()];
    let mut depths = vec![0usize; spans.len()];
    // The intervals still open, each inside the one below it.
    let mut stack: Vec<usize> = Vec::with_capacity(spans.len());
    for &i in &order {
        while stack
            .last()
            .is_some_and(|&top| spans[top].end <= spans[i].start)
        {
            stack.pop();
        }
        if let Some(&top) = stack.last() {
            if spans[top].end < spans[i].end {
                return Ok(Nesting::Crossing {
                    first: top,
                    second: i,
                });
            }
            parents[i] = top;
        }
        depths[i] = stack.len();
        stack.push(i);
    }
    Ok(Nesting::Laminar(Forest {
        spans: spans.to_vec(),
        order,
        parents,
        depths,
    }))
}

/// Whether `nesting` is true of `spans` (SPAN-NEST).
///
/// A crossing: both indices are intervals of the input, different, and the four strict
/// inequalities hold. Any pair that truly crosses passes, the one [`nest`] reports or another:
/// one crossing is enough to say the intervals do not nest. A forest: it holds exactly the
/// intervals given, none empty; each parent contains its child, and a parent equal to its child
/// was given earlier (so no interval is its own ancestor); and the children of each parent, and
/// the roots, taken by start, each end no later than the next starts. Then any two intervals
/// are nested or disjoint, and each parent is the innermost interval that contains its child.
/// What the forest answers from beside its parents is confirmed too, apart from the code that
/// wrote it: each depth is 0 for a root and one more than its parent's otherwise, and the order
/// [`Forest::innermost`] reads is the canonical one, every interval once. While it runs it
/// takes 8 bytes an interval, the order by parent and start; a crossing takes none.
///
/// # Example
///
/// ```
/// use fastwsp::ground::span::{nest, check_nesting, Span};
///
/// let spans = [Span::new(0, 10, 1)?, Span::new(2, 5, 2)?];
/// let nesting = nest(&spans)?;
/// assert!(check_nesting(&spans, &nesting));
/// // The same forest is not the forest of other intervals.
/// assert!(!check_nesting(&[Span::new(0, 10, 1)?, Span::new(2, 6, 2)?], &nesting));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn check_nesting(spans: &[Span], nesting: &Nesting) -> bool {
    let forest = match nesting {
        Nesting::Crossing { first, second } => {
            let (Some(a), Some(b)) = (spans.get(*first), spans.get(*second)) else {
                return false;
            };
            return first != second && a.start < b.start && b.start < a.end && a.end < b.end;
        }
        Nesting::Laminar(forest) => forest,
    };
    if forest.spans != spans
        || forest.parents.len() != spans.len()
        || forest.depths.len() != spans.len()
        || forest.order.len() != spans.len()
        || spans.iter().any(|span| span.start >= span.end)
    {
        return false;
    }
    for (i, &parent) in forest.parents.iter().enumerate() {
        if parent == ROOT {
            if forest.depths[i] != 0 {
                return false;
            }
            continue;
        }
        let (Some(outer), inner) = (spans.get(parent), spans[i]) else {
            return false;
        };
        let contains = outer.start <= inner.start && inner.end <= outer.end;
        let equal = (outer.start, outer.end) == (inner.start, inner.end);
        if !contains || (equal && parent >= i) {
            return false;
        }
        if forest.depths[parent].checked_add(1) != Some(forest.depths[i]) {
            return false;
        }
    }
    // The order, strictly rising by start, then the longer first, then as given: as many
    // entries as intervals, each an interval, no two the same, so every interval once.
    let place = |i: usize| spans.get(i).map(|span| (span.start, Reverse(span.end), i));
    let rising =
        |pair: &[usize]| matches!((place(pair[0]), place(pair[1])), (Some(a), Some(b)) if a < b);
    if !forest.order.iter().all(|&i| i < spans.len()) || !forest.order.windows(2).all(rising) {
        return false;
    }
    let mut siblings: Vec<usize> = (0..spans.len()).collect();
    siblings.sort_unstable_by_key(|&i| (forest.parents[i], spans[i].start));
    siblings.windows(2).all(|pair| {
        forest.parents[pair[0]] != forest.parents[pair[1]]
            || spans[pair[0]].end <= spans[pair[1]].start
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const E1: &str = "aé€😀z";

    fn sp(start: usize, end: usize, label: u32) -> Span {
        Span::new(start, end, label).unwrap()
    }

    fn lengths(ix: &UnitIndex) -> [usize; 3] {
        [
            ix.len(Unit::Byte),
            ix.len(Unit::Scalar),
            ix.len(Unit::Utf16),
        ]
    }

    fn reason(e: Error) -> (&'static str, String) {
        match e {
            Error::OutsideDomain { operation, reason } => (operation, reason),
            other => panic!("not OutsideDomain: {other:?}"),
        }
    }

    fn runs(c: &Cover) -> Vec<(usize, usize, Vec<u32>)> {
        c.runs()
            .map(|r| (r.start(), r.end(), r.labels().to_vec()))
            .collect()
    }

    /// The boundaries of a text, by the standard library's own encoders: the reference the
    /// index is held to.
    fn boundaries(text: &str) -> Vec<[usize; 3]> {
        let mut out = vec![[0; 3]];
        for (i, c) in text.char_indices() {
            let end = i + c.len_utf8();
            out.push([
                end,
                text[..end].chars().count(),
                text[..end].encode_utf16().count(),
            ]);
        }
        out
    }

    /// Every text of up to `most` characters over one character of each width.
    fn small_texts(most: usize) -> Vec<String> {
        let mut texts = vec![String::new()];
        let mut from = 0;
        for _ in 0..most {
            let until = texts.len();
            for i in from..until {
                for c in ['a', 'é', '€', '😀'] {
                    let mut t = texts[i].clone();
                    t.push(c);
                    texts.push(t);
                }
            }
            from = until;
        }
        texts
    }

    #[test]
    fn units_are_named_and_read_by_name() {
        let names: Vec<&str> = Unit::ALL.iter().map(|unit| unit.name()).collect();
        assert_eq!(names, ["byte", "scalar", "utf16"]);
        assert_eq!(Unit::ALL, [Unit::Byte, Unit::Scalar, Unit::Utf16]);
        for &unit in Unit::ALL {
            assert_eq!(Unit::named(unit.name()).unwrap(), unit);
        }
        let (operation, why) = reason(Unit::named("chars").unwrap_err());
        assert_eq!(operation, "a unit of offsets");
        assert!(why.contains("\"chars\""), "{why}");
        assert!(Unit::named("").is_err() && Unit::named("Byte").is_err());
    }

    #[test]
    fn the_worked_text_converts_at_every_width() {
        use Unit::{Byte, Scalar, Utf16};
        for stride in [1, 4, 5, 64] {
            let ix = UnitIndex::new(E1, stride).unwrap();
            assert_eq!([ix.len(Byte), ix.len(Scalar), ix.len(Utf16)], [11, 5, 6]);
            assert_eq!(ix.stride(), stride);
            assert_eq!(ix.convert(E1, 10, Byte, Utf16).unwrap(), 5);
            assert_eq!(ix.convert(E1, 10, Byte, Scalar).unwrap(), 4);
            assert_eq!(ix.convert(E1, 3, Utf16, Byte).unwrap(), 6);
            assert_eq!(ix.convert(E1, 5, Utf16, Scalar).unwrap(), 4);
            assert_eq!(ix.convert(E1, 4, Scalar, Byte).unwrap(), 10);
            assert_eq!(ix.convert(E1, 11, Byte, Utf16).unwrap(), 6);
            assert_eq!(ix.convert(E1, 3, Byte, Byte).unwrap(), 3);
            let refused = |offset, from, to| reason(ix.convert(E1, offset, from, to).unwrap_err());
            let inside =
                "byte offset 2 is inside a character; the boundaries beside it are 1 and 3";
            assert_eq!(refused(2, Byte, Byte), ("a unit index", inside.into()));
            assert_eq!(refused(2, Byte, Utf16).1, inside);
            assert_eq!(
                refused(8, Byte, Scalar).1,
                "byte offset 8 is inside a character; the boundaries beside it are 6 and 10"
            );
            assert_eq!(
                refused(4, Utf16, Byte).1,
                "utf16 offset 4 is inside a character; the boundaries beside it are 3 and 5"
            );
            assert_eq!(
                refused(7, Utf16, Byte).1,
                "utf16 offset 7 is past the end, 6"
            );
            assert_eq!(
                refused(6, Scalar, Byte).1,
                "scalar offset 6 is past the end, 5"
            );
            assert_eq!(
                refused(12, Byte, Byte).1,
                "byte offset 12 is past the end, 11"
            );
            assert_eq!(ix.neighbours(E1, 8, Byte).unwrap(), (6, 10));
            assert_eq!(ix.neighbours(E1, 6, Byte).unwrap(), (6, 6));
            assert_eq!(ix.neighbours(E1, 4, Utf16).unwrap(), (3, 5));
            let (operation, why) = reason(ix.neighbours(E1, 7, Utf16).unwrap_err());
            assert_eq!(
                (operation, why.as_str()),
                ("a unit index", "utf16 offset 7 is past the end, 6")
            );
            assert!(ix.convert(E1, usize::MAX, Scalar, Byte).is_err());
            assert!(ix.neighbours(E1, usize::MAX, Byte).is_err());
        }
    }

    #[test]
    fn the_index_has_the_marks_bytes_and_digests_worked_by_hand() {
        let marks = |stride| UnitIndex::new(E1, stride).unwrap().marks;
        assert_eq!(marks(64), Vec::<[usize; 3]>::new());
        assert_eq!(marks(4), [[6, 3, 3], [10, 4, 5]]);
        assert_eq!(marks(5), [[6, 3, 3], [10, 4, 5]]);
        let one = [1, 3, 3, 6, 6, 6, 10, 10, 10, 10, 11];
        assert_eq!(marks(1).iter().map(|m| m[0]).collect::<Vec<_>>(), one);
        assert_eq!(marks(1)[10], [11, 5, 6]);
        for (stride, len, digest) in [
            (
                64,
                53,
                "3662ebaee121a870f20d73c16f335fcb0dec954b2b1703e85e4d9f1e2c134739",
            ),
            (
                4,
                101,
                "8e9cc17552bb2f1eb83ef6522a9a9bda54c1492143b64afb75eb104e54396f08",
            ),
            (
                5,
                101,
                "28d84874d6a9152fbaf1bdd3d165c376b95f5c85c67816f4253856243209d223",
            ),
            (
                1,
                317,
                "73b080aba175d5671bda080c2a064913991be49133823553ef82e30b820a5414",
            ),
        ] {
            let ix = UnitIndex::new(E1, stride).unwrap();
            assert_eq!((ix.bytes().len(), ix.marks()), (len, 11 / stride));
            assert_eq!(ix.digest(), digest, "stride {stride}");
            assert_eq!(ix.digest(), hex(&sha256(&ix.bytes())));
            assert_eq!(UnitIndex::read(&ix.bytes()).unwrap(), ix);
            assert!(check_index(E1, &ix));
        }
    }

    #[test]
    fn the_empty_text_is_an_index_of_nothing() {
        let ix = UnitIndex::new("", 1).unwrap();
        assert_eq!((lengths(&ix), ix.marks()), ([0, 0, 0], 0));
        for &from in Unit::ALL {
            for &to in Unit::ALL {
                assert_eq!(ix.convert("", 0, from, to).unwrap(), 0);
                assert!(ix.convert("", 1, from, to).is_err());
            }
            assert_eq!(ix.neighbours("", 0, from).unwrap(), (0, 0));
        }
        let mut bytes = b"span-units 1\n".to_vec();
        bytes.extend([1, 0, 0, 0, 0, 0, 0, 0]);
        bytes.extend([0; 32]);
        assert_eq!(ix.bytes(), bytes);
        assert_eq!(
            ix.digest(),
            "4605a31ea9b36a9cd615536c69221832064e4b43470600ba61c7e4926fb50291"
        );
        assert!(check_index("", &ix) && !check_index("a", &ix));
    }

    #[test]
    fn the_examples_of_the_two_rfcs_count_as_they_print() {
        // RFC 3629, section 7, and RFC 2781, section 5: (text, bytes, scalar values, units).
        for (text, counted) in [
            ("\u{41}\u{2262}\u{391}\u{2E}", [7, 4, 4]),
            ("\u{D55C}\u{AD6D}\u{C5B4}", [9, 3, 3]),
            ("\u{65E5}\u{672C}\u{8A9E}", [9, 3, 3]),
            ("\u{FEFF}\u{233B4}", [7, 2, 3]),
            ("\u{12345}=Ra", [7, 4, 5]),
        ] {
            let ix = UnitIndex::new(text, 2).unwrap();
            assert_eq!(lengths(&ix), counted, "{text:?}");
            assert!(check_index(text, &ix));
        }
        assert_eq!(
            "\u{41}\u{2262}\u{391}\u{2E}".as_bytes(),
            [0x41, 0xE2, 0x89, 0xA2, 0xCE, 0x91, 0x2E]
        );
        assert_eq!(
            "\u{FEFF}\u{233B4}".as_bytes(),
            [0xEF, 0xBB, 0xBF, 0xF0, 0xA3, 0x8E, 0xB4]
        );
        let utf16: Vec<u16> = "\u{12345}=Ra".encode_utf16().collect();
        assert_eq!(utf16, [0xD808, 0xDF45, 0x3D, 0x52, 0x61]);
        let ix = UnitIndex::new("\u{12345}=Ra", 1).unwrap();
        assert_eq!(
            ix.convert("\u{12345}=Ra", 2, Unit::Utf16, Unit::Byte)
                .unwrap(),
            4
        );
        assert!(ix
            .convert("\u{12345}=Ra", 1, Unit::Utf16, Unit::Byte)
            .is_err());
    }

    #[test]
    fn every_small_text_converts_as_the_standard_encoders_count_at_every_stride() {
        for text in small_texts(4) {
            let bounds = boundaries(&text);
            let last = *bounds.last().unwrap();
            for stride in [1, 2, 3, 5, 64] {
                let ix = UnitIndex::new(&text, stride).unwrap();
                assert_eq!(ix.totals, last);
                assert_eq!(ix.marks(), text.len() / stride);
                for (k, mark) in ix.marks.iter().enumerate() {
                    let first = bounds.iter().find(|b| b[0] >= (k + 1) * stride).unwrap();
                    assert_eq!(mark, first, "{text:?} stride {stride} mark {}", k + 1);
                }
                assert!(check_index(&text, &ix));
                assert_eq!(UnitIndex::read(&ix.bytes()).unwrap(), ix);
                for &from in Unit::ALL {
                    let f = from.field();
                    for offset in 0..=last[f] + 1 {
                        let at = bounds.iter().find(|b| b[f] == offset);
                        let beside = ix.neighbours(&text, offset, from);
                        match at {
                            Some(b) => assert_eq!(beside.unwrap(), (offset, offset), "{b:?}"),
                            None if offset > last[f] => assert!(beside.is_err()),
                            None => {
                                let lo = bounds.iter().rev().find(|b| b[f] < offset).unwrap()[f];
                                let hi = bounds.iter().find(|b| b[f] > offset).unwrap()[f];
                                assert_eq!(beside.unwrap(), (lo, hi));
                            }
                        }
                        for &to in Unit::ALL {
                            let got = ix.convert(&text, offset, from, to);
                            match at {
                                Some(b) => {
                                    assert_eq!(got.clone().unwrap(), b[to.field()]);
                                    let back = ix.convert(&text, b[to.field()], to, from);
                                    assert_eq!(back.unwrap(), offset);
                                }
                                None => assert!(got.is_err(), "{text:?} {offset} {from:?}"),
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn an_index_is_refused_at_stride_zero_and_past_its_marks() {
        let (operation, why) = reason(UnitIndex::new("abc", 0).unwrap_err());
        assert_eq!((operation, why.as_str()), ("a unit index", "a stride of 0"));
        let long = "a".repeat(MAX_MARKS + 1);
        let why = reason(UnitIndex::new(&long, 1).unwrap_err()).1;
        assert!(
            why.contains("1048577 marks") && why.contains("MAX_MARKS, 1048576"),
            "{why}"
        );
        let most = UnitIndex::new(&long[1..], 1).unwrap();
        assert_eq!(most.marks(), MAX_MARKS);
        assert_eq!(
            most.convert(&long[1..], MAX_MARKS, Unit::Byte, Unit::Utf16)
                .unwrap(),
            MAX_MARKS
        );
        assert_eq!(UnitIndex::new(&long, 2).unwrap().marks(), MAX_MARKS / 2);
        assert_eq!(UnitIndex::new(&long, usize::MAX).unwrap().marks(), 0);
    }

    #[test]
    fn a_text_the_index_was_not_built_from_is_refused_or_found_out_never_a_panic() {
        let ix = UnitIndex::new(E1, 4).unwrap();
        let why = reason(ix.convert("abc", 1, Unit::Byte, Unit::Byte).unwrap_err()).1;
        assert_eq!(why, "the text has 3 bytes and the index was built from 11");
        // The same 11 bytes in another order: mark 1 is at byte 6, inside its second character.
        let other = "😀€éaz";
        assert!(!check_index(other, &ix));
        for &unit in Unit::ALL {
            for offset in 0..=12 {
                let _ = ix.convert(other, offset, unit, Unit::Byte);
                let _ = ix.neighbours(other, offset, unit);
            }
        }
        let why = reason(ix.convert(other, 7, Unit::Byte, Unit::Scalar).unwrap_err()).1;
        assert_eq!(why, "the index was not built from this text");
        // Eleven one-byte characters: the scalar marks run out before the text does.
        let plain = "abcdefghijk";
        assert!(!check_index(plain, &ix));
        for offset in 0..=11 {
            let _ = ix.convert(plain, offset, Unit::Scalar, Unit::Byte);
        }
    }

    #[test]
    fn a_forged_index_is_refused_by_the_checker() {
        let ix = UnitIndex::new(E1, 4).unwrap();
        let forge = |change: &dyn Fn(&mut UnitIndex)| {
            let mut forged = ix.clone();
            change(&mut forged);
            check_index(E1, &forged)
        };
        assert!(forge(&|_| ()));
        for i in 0..3 {
            assert!(!forge(&|f| f.totals[i] += 1), "total {i} plus one");
            assert!(!forge(&|f| f.totals[i] -= 1), "total {i} less one");
        }
        assert!(
            !forge(&|f| f.marks[0] = [10, 4, 5]),
            "a mark moved to the next boundary"
        );
        assert!(!forge(&|f| f.marks[0] = [7, 3, 3]), "a mark off a boundary");
        assert!(
            !forge(&|f| f.marks[0] = [3, 2, 2]),
            "a mark before its byte"
        );
        assert!(
            !forge(&|f| f.marks[1] = [10, 4, 4]),
            "a mark with a wrong count of units"
        );
        assert!(!forge(&|f| f.marks.truncate(1)), "one mark short");
        assert!(!forge(&|f| f.marks.push([11, 5, 6])), "one mark more");
        assert!(
            forge(&|f| f.stride = 5),
            "strides 4 and 5 give this text the same marks"
        );
        assert!(
            !forge(&|f| f.stride = 3),
            "another stride takes other marks"
        );
        assert!(!forge(&|f| f.stride = 0));
        assert!(!forge(&|f| f.stride = usize::MAX));
    }

    #[test]
    fn index_bytes_that_are_not_canonical_are_refused_with_the_field() {
        let good = UnitIndex::new(E1, 4).unwrap().bytes();
        let unread = |bytes: &[u8]| {
            let (operation, why) = reason(UnitIndex::read(bytes).unwrap_err());
            assert_eq!(operation, "a unit index read from bytes");
            why
        };
        let with = |at: usize, v: u64| {
            let mut b = good.clone();
            b[at..at + 8].copy_from_slice(&v.to_le_bytes());
            b
        };
        assert!(unread(b"span-units 2\n").contains("header"));
        assert!(unread(&[]).contains("header"));
        assert!(unread(&good[..20]).contains("the bytes end inside the stride"));
        assert!(unread(&good[..good.len() - 1]).contains("100 bytes, where 2 marks take 101"));
        let mut longer = good.clone();
        longer.push(0);
        assert!(unread(&longer).contains("102 bytes"));
        assert_eq!(unread(&with(13, 0)), "the stride is 0");
        assert!(unread(&with(29, 12)).contains("not scalars <= utf16 <= bytes"));
        assert!(unread(&with(37, 4)).contains("not scalars <= utf16 <= bytes"));
        assert!(unread(&with(45, 3)).contains("3 marks"));
        assert!(unread(&with(13, 3)).contains("2 marks"));
        assert!(unread(&with(53, 12)).contains("mark 1"));
        assert!(unread(&with(77, 5)).contains("mark 2"));
        assert!(unread(&with(85, 2)).contains("mark 2"));
        // Every byte changed, one at a time: read or refused, and what is read writes itself.
        for at in 0..good.len() {
            let mut b = good.clone();
            b[at] ^= 0x01;
            if let Ok(ix) = UnitIndex::read(&b) {
                assert_eq!(ix.bytes(), b);
                let true_one = UnitIndex::new(E1, ix.stride()).unwrap();
                assert_eq!(check_index(E1, &ix), ix == true_one, "byte {at}");
                for &unit in Unit::ALL {
                    for offset in 0..14 {
                        let _ = ix.convert(E1, offset, unit, Unit::Utf16);
                    }
                }
            }
        }
        let many = (MAX_MARKS as u64 + 1).to_le_bytes();
        let mut big = b"span-units 1\n".to_vec();
        big.extend([1u64.to_le_bytes(), many, [0; 8], [0; 8], many].concat());
        assert!(unread(&big).contains("at most 1048576"));
    }

    #[test]
    fn a_span_holds_what_it_is_given_and_refuses_a_start_past_its_end() {
        let span = sp(2, 6, 7);
        assert_eq!(
            (span.start(), span.end(), span.label(), span.is_empty()),
            (2, 6, 7, false)
        );
        assert!(sp(3, 3, 0).is_empty() && sp(0, 0, u32::MAX).is_empty());
        let whole = sp(0, usize::MAX, u32::MAX);
        assert_eq!((whole.end(), whole.label()), (usize::MAX, u32::MAX));
        let (operation, why) = reason(Span::new(5, 4, 0).unwrap_err());
        assert_eq!(
            (operation, why.as_str()),
            ("a span", "the start 5 is past the end 4")
        );
        assert!(Span::new(usize::MAX, 0, 0).is_err());
    }

    #[test]
    fn the_worked_cover_has_an_overlap_a_merge_and_an_empty_interval() {
        let spans = [sp(2, 6, 7), sp(4, 9, 3), sp(6, 9, 7), sp(10, 10, 5)];
        let c = cover(12, &spans).unwrap();
        assert_eq!(
            runs(&c),
            [
                (0, 2, vec![]),
                (2, 4, vec![7]),
                (4, 9, vec![3, 7]),
                (9, 12, vec![])
            ]
        );
        assert_eq!((c.len(), c.count()), (12, 4));
        assert_eq!(c.run(2).unwrap().labels(), [3, 7]);
        assert!(c.run(4).is_none() && c.run(usize::MAX).is_none());
        assert_eq!(c.runs().len(), 4);
        let bytes = c.bytes();
        assert_eq!(bytes.len(), 137);
        assert_eq!(&bytes[..13], b"span-cover 1\n");
        assert_eq!(
            bytes[13..29],
            [12, 0, 0, 0, 0, 0, 0, 0, 4, 0, 0, 0, 0, 0, 0, 0]
        );
        assert_eq!(bytes[77..81], [7, 0, 0, 0]);
        assert_eq!(
            c.digest(),
            "85f6030cad5367c2b86034f31a3f6dd1547c72461dd901840b85c55f9ba2bc8b"
        );
        assert_eq!(c.digest(), hex(&sha256(&bytes)));
        assert_eq!(Cover::read(&bytes).unwrap(), c);
        assert!(check_cover(12, &spans, &c));
    }

    #[test]
    fn covers_at_the_extremes() {
        let none = cover(0, &[]).unwrap();
        assert_eq!((none.count(), none.len(), none.bytes().len()), (0, 0, 29));
        assert_eq!(none.bytes()[13..], [0; 16]);
        assert_eq!(
            none.digest(),
            "9a952ae2faabeb56cd084f0bdb875064fd8a95c90d85517b3710fb6f9885c678"
        );
        assert!(check_cover(0, &[], &none) && none.run(0).is_none());
        assert_eq!(cover(0, &[sp(0, 0, 9)]).unwrap(), none);
        let gap = cover(5, &[]).unwrap();
        assert_eq!(runs(&gap), [(0, 5, vec![])]);
        assert_eq!(
            gap.digest(),
            "286ad727f22de05124de548ebd3492371d5c8dde4f9cc977c100e52f87f658c4"
        );
        assert_eq!(
            runs(&cover(4, &[sp(0, 2, 1), sp(2, 4, 1)]).unwrap()),
            [(0, 4, vec![1])]
        );
        assert_eq!(
            runs(&cover(4, &[sp(0, 2, 1), sp(2, 4, 2)]).unwrap()),
            [(0, 2, vec![1]), (2, 4, vec![2])]
        );
        let whole = [sp(0, usize::MAX, u32::MAX)];
        let all = cover(usize::MAX, &whole).unwrap();
        assert_eq!(runs(&all), [(0, usize::MAX, vec![u32::MAX])]);
        assert!(check_cover(usize::MAX, &whole, &all));
        assert_eq!(Cover::read(&all.bytes()).unwrap(), all);
        #[cfg(target_pointer_width = "64")]
        assert_eq!(
            all.digest(),
            "acdd731ecfa9f645931a5f14250e5a662fa4278e322f67fcdda7d9b8ff12dc2c"
        );
        let ends = cover(
            usize::MAX,
            &[sp(usize::MAX - 1, usize::MAX, 0), sp(0, 1, 0)],
        )
        .unwrap();
        assert_eq!(ends.count(), 3);
    }

    #[test]
    fn a_cover_is_refused_past_the_sequence_and_past_its_sizes() {
        let (operation, why) = reason(cover(3, &[sp(0, 4, 0)]).unwrap_err());
        assert_eq!(
            (operation, why.as_str()),
            (
                "a cover of spans",
                "interval 0 ends at 4, past the length 3"
            )
        );
        assert!(
            cover(3, &[sp(0, 3, 0), sp(4, 4, 0)]).is_err(),
            "an empty one past the end too"
        );
        assert!(cover(3, &[sp(3, 3, 0)]).is_ok());
        assert!(!check_cover(3, &[sp(0, 4, 0)], &cover(3, &[]).unwrap()));
        // n intervals [i, 2n - i) labelled i: 2n - 1 runs and n² labels.
        let staircase =
            |n: usize| -> Vec<Span> { (0..n).map(|i| sp(i, 2 * n - i, i as u32)).collect() };
        let five = cover(10, &staircase(5)).unwrap();
        assert_eq!((five.count(), five.labels.len()), (9, 25));
        let most = staircase(2048);
        let held = cover(4096, &most).unwrap();
        assert_eq!((held.count(), held.labels.len()), (4095, MAX_CELLS));
        assert!(check_cover(4096, &most, &held));
        let why = reason(cover(4098, &staircase(2049)).unwrap_err()).1;
        assert_eq!(why, "more than MAX_CELLS, 4194304, labels over the runs");
        let many = vec![sp(0, 1, 0); MAX_SPANS + 1];
        let why = reason(cover(1, &many).unwrap_err()).1;
        assert_eq!(why, "4194305 intervals, past MAX_SPANS, 4194304");
        let (operation, why) = reason(nest(&many).unwrap_err());
        assert_eq!(
            (operation, why.as_str()),
            (
                "a nesting of spans",
                "4194305 intervals, past MAX_SPANS, 4194304"
            )
        );
        assert_eq!(runs(&cover(1, &many[1..]).unwrap()), [(0, 1, vec![0])]);
    }

    /// Every list of up to `most` intervals `[s, e)` within `len`, with labels below `labels`.
    fn small_lists(len: usize, labels: u32, most: usize, empty: bool) -> Vec<Vec<Span>> {
        let mut one = Vec::new();
        for s in 0..=len {
            for e in s..=len {
                for l in 0..labels {
                    if empty || s < e {
                        one.push(sp(s, e, l));
                    }
                }
            }
        }
        let mut lists = vec![vec![]];
        let mut from = 0;
        for _ in 0..most {
            let until = lists.len();
            for i in from..until {
                for &span in &one {
                    let mut list = lists[i].clone();
                    list.push(span);
                    lists.push(list);
                }
            }
            from = until;
        }
        lists
    }

    #[test]
    fn every_small_cover_keeps_the_laws_against_a_count_by_position() {
        for len in 0..=4 {
            for spans in small_lists(len, 2, 2, true) {
                let c = cover(len, &spans).unwrap();
                let at = |p: usize| -> Vec<u32> {
                    let mut labels: Vec<u32> = spans
                        .iter()
                        .filter(|s| s.start() <= p && p < s.end())
                        .map(Span::label)
                        .collect();
                    labels.sort_unstable();
                    labels.dedup();
                    labels
                };
                let mut next = 0;
                for (i, run) in c.runs().enumerate() {
                    assert!(run.start() == next && run.start() < run.end(), "{spans:?}");
                    for p in run.start()..run.end() {
                        assert_eq!(run.labels(), at(p), "{spans:?} at {p}");
                    }
                    if i > 0 {
                        assert_ne!(c.run(i - 1).unwrap().labels(), run.labels(), "{spans:?}");
                    }
                    next = run.end();
                }
                assert_eq!(next, len);
                assert!(c.count() <= 2 * spans.len() + 1);
                for label in 0..2 {
                    let carried: usize = c
                        .runs()
                        .filter(|r| r.labels().contains(&label))
                        .map(|r| r.end() - r.start())
                        .sum();
                    assert_eq!(
                        carried,
                        (0..len).filter(|&p| at(p).contains(&label)).count()
                    );
                }
                assert!(check_cover(len, &spans, &c));
                assert_eq!(Cover::read(&c.bytes()).unwrap(), c);
                let mut back: Vec<Span> = spans.iter().rev().copied().collect();
                back.extend(spans.first());
                assert_eq!(cover(len, &back).unwrap().bytes(), c.bytes(), "{spans:?}");
                // Every other list of this size has another cover, or the same sets everywhere.
                for other in small_lists(len, 2, 1, true) {
                    let same = (0..len).all(|p| {
                        at(p)
                            == [0u32, 1]
                                .into_iter()
                                .filter(|&l| {
                                    other
                                        .iter()
                                        .any(|s| s.label() == l && s.start() <= p && p < s.end())
                                })
                                .collect::<Vec<_>>()
                    });
                    assert_eq!(check_cover(len, &other, &c), same, "{spans:?} {other:?}");
                }
            }
        }
    }

    #[test]
    fn a_forged_cover_is_refused_by_the_checker() {
        let spans = [sp(2, 6, 7), sp(4, 9, 3), sp(6, 9, 7), sp(10, 10, 5)];
        let good = cover(12, &spans).unwrap();
        let forge = |change: &dyn Fn(&mut Cover)| {
            let mut forged = good.clone();
            change(&mut forged);
            check_cover(12, &spans, &forged)
        };
        assert!(forge(&|_| ()));
        assert!(!forge(&|c| c.ends[0] = 3), "a boundary moved by one");
        assert!(
            !forge(&|c| c.ends[1] = 5),
            "a boundary moved by one, inside both labels"
        );
        assert!(
            !forge(&|c| c.ends[2] = 10),
            "a run carried past its intervals"
        );
        assert!(
            !forge(&|c| {
                c.labels.insert(0, 3);
                c.firsts = vec![0, 1, 2, 4, 4];
            }),
            "a label added to a gap"
        );
        assert!(
            !forge(&|c| {
                c.labels = vec![7, 7];
                c.firsts = vec![0, 0, 1, 2, 2];
            }),
            "a label removed"
        );
        assert!(
            !forge(&|c| {
                c.labels = vec![7, 7, 3];
                c.firsts = vec![0, 0, 1, 3, 3];
            }),
            "labels out of order"
        );
        assert!(
            !forge(&|c| {
                c.ends = vec![2, 9, 12];
                c.labels = vec![7];
                c.firsts = vec![0, 0, 1, 1];
            }),
            "two runs merged"
        );
        assert!(
            !forge(&|c| {
                c.ends = vec![1, 2, 4, 9, 12];
                c.firsts = vec![0, 0, 0, 1, 3, 3];
            }),
            "one run split in two with equal sets"
        );
        assert!(!forge(&|c| c.len = 13), "the length changed");
        assert!(
            !forge(&|c| *c.ends.last_mut().unwrap() = 11),
            "runs that stop short"
        );
        assert!(!forge(&|c| c.ends[1] = 2), "an empty run");
        assert!(!check_cover(12, &spans[..2], &good));
        assert!(!check_cover(12, &[], &good));
        assert!(!check_cover(11, &spans, &good));
        assert!(
            check_cover(12, &[sp(2, 9, 7), sp(4, 9, 3)], &good),
            "the same sets at each place"
        );
    }

    #[test]
    fn cover_bytes_that_are_not_canonical_are_refused_with_the_field() {
        let good = cover(12, &[sp(2, 6, 7), sp(4, 9, 3)]).unwrap().bytes();
        let unread = |bytes: &[u8]| {
            let (operation, why) = reason(Cover::read(bytes).unwrap_err());
            assert_eq!(operation, "a cover read from bytes");
            why
        };
        let build = |len: u64, list: &[(u64, u64, &[u32])]| {
            let mut b = b"span-cover 1\n".to_vec();
            b.extend(len.to_le_bytes());
            b.extend((list.len() as u64).to_le_bytes());
            for (start, end, labels) in list {
                b.extend(
                    [*start, *end, labels.len() as u64]
                        .map(u64::to_le_bytes)
                        .concat(),
                );
                b.extend(labels.iter().flat_map(|l| l.to_le_bytes()));
            }
            b
        };
        assert_eq!(
            build(
                12,
                &[
                    (0, 2, &[]),
                    (2, 4, &[7]),
                    (4, 6, &[3, 7]),
                    (6, 9, &[3]),
                    (9, 12, &[])
                ]
            ),
            good
        );
        assert!(unread(b"span-cover 2\n").contains("header"));
        assert!(unread(&good[..good.len() - 1]).contains("the bytes end inside"));
        let mut longer = good.clone();
        longer.push(0);
        assert_eq!(unread(&longer), "1 bytes follow the last field");
        assert!(unread(&build(4, &[(0, 2, &[]), (3, 4, &[1])])).contains("run 1 is [3, 4)"));
        assert!(unread(&build(4, &[(1, 4, &[])])).contains("run 0"));
        assert!(unread(&build(4, &[(0, 0, &[]), (0, 4, &[1])])).contains("run 0 is [0, 0)"));
        assert!(unread(&build(4, &[(0, 5, &[])])).contains("within 4"));
        assert!(
            unread(&build(4, &[(0, 2, &[2, 1]), (2, 4, &[])])).contains("do not strictly increase")
        );
        assert!(
            unread(&build(4, &[(0, 2, &[1, 1]), (2, 4, &[])])).contains("do not strictly increase")
        );
        assert!(unread(&build(4, &[(0, 2, &[1]), (2, 4, &[1])]))
            .contains("carries the labels of the run before it"));
        assert!(unread(&build(4, &[(0, 2, &[]), (2, 4, &[])])).contains("carries the labels"));
        assert!(
            unread(&build(4, &[(0, 2, &[1])])).contains("the runs end at 2, where the length is 4")
        );
        assert!(unread(&build(0, &[(0, 0, &[])])).contains("run 0"));
        assert!(unread(&build(4, &[])).contains("the runs end at 0"));
        let mut cells = b"span-cover 1\n".to_vec();
        cells.extend(
            [4u64, 1, 0, 4, MAX_CELLS as u64 + 1]
                .map(u64::to_le_bytes)
                .concat(),
        );
        assert!(unread(&cells).contains("MAX_CELLS"));
        let mut runs = b"span-cover 1\n".to_vec();
        runs.extend([4u64, u64::MAX].map(u64::to_le_bytes).concat());
        #[cfg(target_pointer_width = "64")]
        assert!(unread(&runs).contains("the bytes end inside a run's start"));
        runs.truncate(21);
        assert!(unread(&runs).contains("the number of runs"));
        for at in 0..good.len() {
            let mut b = good.clone();
            b[at] ^= 0x01;
            if let Ok(c) = Cover::read(&b) {
                assert_eq!(c.bytes(), b);
                assert!(
                    !check_cover(12, &[sp(2, 6, 7), sp(4, 9, 3)], &c),
                    "byte {at}"
                );
            }
        }
    }

    #[test]
    fn the_worked_forest_has_a_tie_and_answers_each_position() {
        let spans = [
            sp(0, 10, 1),
            sp(2, 5, 2),
            sp(2, 5, 3),
            sp(6, 9, 2),
            sp(7, 8, 4),
            sp(12, 14, 1),
        ];
        let nesting = nest(&spans).unwrap();
        let f = nesting.forest().unwrap();
        assert!(nesting.crossing().is_none());
        assert_eq!((f.len(), f.is_empty()), (6, false));
        let parents: Vec<_> = (0..6).map(|i| f.parent(i)).collect();
        assert_eq!(parents, [None, Some(0), Some(1), Some(0), Some(3), None]);
        let depths: Vec<_> = (0..6).map(|i| f.depth(i).unwrap()).collect();
        assert_eq!(depths, [0, 1, 2, 1, 2, 0]);
        assert_eq!((f.parent(6), f.depth(6), f.span(6)), (None, None, None));
        assert_eq!((f.parent(usize::MAX), f.depth(usize::MAX)), (None, None));
        assert_eq!(f.span(4), Some(spans[4]));
        for (position, chain) in [
            (0, vec![0]),
            (2, vec![0, 1, 2]),
            (4, vec![0, 1, 2]),
            (5, vec![0]),
            (7, vec![0, 3, 4]),
            (9, vec![0]),
            (10, vec![]),
            (11, vec![]),
            (14, vec![]),
            (usize::MAX, vec![]),
            (13, vec![5]),
        ] {
            assert_eq!(f.chain(position), chain, "position {position}");
            assert_eq!(f.innermost(position), chain.last().copied());
        }
        let bytes = nesting.bytes();
        assert_eq!(bytes.len(), 190);
        assert_eq!(
            nesting.digest(),
            "8e049ae2f337908355aa3e2f89f62e70bc0bdde2275b5fda6b2b7e2817b22114"
        );
        assert_eq!(nesting.digest(), hex(&sha256(&bytes)));
        assert_eq!(Nesting::read(&bytes).unwrap(), nesting);
        assert!(check_nesting(&spans, &nesting));
    }

    #[test]
    fn crossing_abutting_shared_ends_and_nothing() {
        let parents = |spans: &[Span]| -> Vec<Option<usize>> {
            let nesting = nest(spans).unwrap();
            assert!(check_nesting(spans, &nesting));
            let f = nesting.forest().unwrap();
            (0..spans.len()).map(|i| f.parent(i)).collect()
        };
        let crossed = nest(&[sp(0, 5, 0), sp(3, 8, 0)]).unwrap();
        assert_eq!(
            crossed,
            Nesting::Crossing {
                first: 0,
                second: 1
            }
        );
        assert!(crossed.forest().is_none());
        assert_eq!(crossed.bytes().len(), 32);
        assert_eq!(
            crossed.digest(),
            "2cdf5eb3a7b1835a301f89364d004ebb3fafb1d30282965566495d230cbef813"
        );
        assert_eq!(Nesting::read(&crossed.bytes()).unwrap(), crossed);
        assert_eq!(
            nest(&[sp(3, 8, 0), sp(0, 5, 0)]).unwrap().crossing(),
            Some((1, 0))
        );
        assert_eq!(parents(&[sp(0, 5, 0), sp(5, 8, 0)]), [None, None]);
        assert_eq!(parents(&[sp(0, 5, 0), sp(0, 8, 0)]), [Some(1), None]);
        assert_eq!(parents(&[sp(3, 8, 0), sp(0, 8, 0)]), [Some(1), None]);
        let three = [sp(0, 4, 0), sp(2, 6, 0), sp(5, 9, 0), sp(1, 3, 0)];
        let pair = nest(&three).unwrap();
        assert_eq!(pair.crossing(), Some((3, 1)));
        assert_eq!(
            pair.digest(),
            "4a059a837faadc681d4bf05df735647615680a471a756e5b521cb1cea878b3e5"
        );
        for (first, second) in [(3, 1), (0, 1), (1, 2)] {
            assert!(check_nesting(&three, &Nesting::Crossing { first, second }));
        }
        let none = nest(&[]).unwrap();
        let empty = none.forest().unwrap();
        assert!(empty.is_empty() && empty.chain(0).is_empty());
        assert_eq!(empty.len(), 0);
        assert_eq!(
            (empty.innermost(0), empty.parent(0), empty.span(0)),
            (None, None, None)
        );
        assert_eq!(none.bytes().len(), 22);
        assert_eq!(none.bytes()[14..], [0; 8]);
        assert_eq!(
            none.digest(),
            "ca9a46ec5370f75ceef6508010ac9835bce2e4a47be958e1560ef2dbcd6ad688"
        );
        assert!(check_nesting(&[], &none));
        let wide = [
            sp(0, usize::MAX, u32::MAX),
            sp(usize::MAX - 1, usize::MAX, 0),
        ];
        assert_eq!(parents(&wide), [None, Some(0)]);
        let far = nest(&wide).unwrap();
        assert_eq!(far.forest().unwrap().chain(usize::MAX - 1), [0, 1]);
        assert_eq!(far.forest().unwrap().innermost(usize::MAX), None);
        assert_eq!(Nesting::read(&far.bytes()).unwrap(), far);
    }

    #[test]
    fn an_empty_interval_has_no_place_in_a_nesting() {
        let (operation, why) = reason(nest(&[sp(0, 4, 0), sp(3, 3, 0)]).unwrap_err());
        assert_eq!(operation, "a nesting of spans");
        assert_eq!(
            why,
            "interval 1 is empty: it contains no position and has no place in a nesting"
        );
        assert!(nest(&[sp(0, 0, 0)]).is_err());
    }

    #[test]
    fn every_small_list_nests_or_crosses_as_a_search_of_all_pairs_says() {
        let crosses =
            |a: &Span, b: &Span| a.start() < b.start() && b.start() < a.end() && a.end() < b.end();
        for spans in small_lists(5, 1, 3, false) {
            let n = spans.len();
            let before = |a: usize, b: usize| {
                (spans[a].start(), spans[b].end(), a) < (spans[b].start(), spans[a].end(), b)
            };
            let nesting = nest(&spans).unwrap();
            assert!(check_nesting(&spans, &nesting), "{spans:?}");
            assert_eq!(Nesting::read(&nesting.bytes()).unwrap(), nesting);
            let pairs: Vec<(usize, usize)> = (0..n)
                .flat_map(|a| (0..n).map(move |b| (a, b)))
                .filter(|&(a, b)| crosses(&spans[a], &spans[b]))
                .collect();
            match &nesting {
                Nesting::Crossing { first, second } => {
                    let crossed = |b: usize| pairs.iter().any(|p| p.1 == b);
                    let second_due =
                        (0..n)
                            .filter(|&b| crossed(b))
                            .reduce(|x, y| if before(y, x) { y } else { x });
                    assert_eq!(Some(*second), second_due, "{spans:?}");
                    let first_due = pairs
                        .iter()
                        .filter(|p| p.1 == *second)
                        .map(|p| p.0)
                        .reduce(|x, y| if before(x, y) { y } else { x });
                    assert_eq!(Some(*first), first_due, "{spans:?}");
                }
                Nesting::Laminar(f) => {
                    assert!(pairs.is_empty(), "{spans:?}");
                    // q contains k, an equal one only when it was given earlier.
                    let contains = |q: usize, k: usize| {
                        let (a, b) = (spans[q], spans[k]);
                        q != k
                            && a.start() <= b.start()
                            && b.end() <= a.end()
                            && ((a.start(), a.end()) != (b.start(), b.end()) || q < k)
                    };
                    for k in 0..n {
                        let holders: Vec<usize> = (0..n).filter(|&q| contains(q, k)).collect();
                        let innermost = holders
                            .iter()
                            .copied()
                            .find(|&q| holders.iter().all(|&o| o == q || contains(o, q)));
                        assert_eq!(f.parent(k), innermost, "{spans:?} interval {k}");
                        assert_eq!(f.depth(k), Some(holders.len()));
                    }
                    for p in 0..=6 {
                        let mut holding: Vec<usize> = (0..n)
                            .filter(|&q| spans[q].start() <= p && p < spans[q].end())
                            .collect();
                        holding.sort_by_key(|&q| f.depth(q));
                        assert_eq!(f.chain(p), holding, "{spans:?} at {p}");
                        assert_eq!(f.innermost(p), holding.last().copied());
                    }
                    for (first, second) in (0..n).flat_map(|a| (0..n).map(move |b| (a, b))) {
                        assert!(!check_nesting(&spans, &Nesting::Crossing { first, second }));
                    }
                }
            }
        }
    }

    #[test]
    fn a_forged_nesting_is_refused_by_the_checker() {
        let spans = [
            sp(0, 10, 1),
            sp(2, 5, 2),
            sp(2, 5, 3),
            sp(6, 9, 2),
            sp(7, 8, 4),
            sp(12, 14, 1),
        ];
        let good = nest(&spans).unwrap();
        let forge = |i: usize, parent: usize| {
            let Nesting::Laminar(mut forest) = good.clone() else {
                panic!("the worked forest nests")
            };
            forest.parents[i] = parent;
            check_nesting(&spans, &Nesting::Laminar(forest))
        };
        assert!(forge(2, 1), "the true parent is the control");
        assert!(!forge(2, 0), "the grandparent");
        assert!(!forge(4, 0), "the grandparent");
        assert!(!forge(3, 1), "a sibling");
        assert!(!forge(1, 1), "itself");
        assert!(!forge(1, 2), "an equal interval given later");
        assert!(
            !forge(5, 0),
            "a root given a parent that does not contain it"
        );
        assert!(!forge(1, ROOT), "a child made a root");
        assert!(!forge(4, 6), "a parent that is no interval");
        for (first, second, why) in [
            (0, 1, "a nested pair"),
            (1, 3, "a disjoint pair"),
            (0, 5, "a disjoint pair"),
            (1, 2, "an equal pair"),
            (0, 0, "one interval twice"),
            (0, 6, "an index past the input"),
            (usize::MAX, 0, "an index past the input"),
        ] {
            assert!(
                !check_nesting(&spans, &Nesting::Crossing { first, second }),
                "{why}"
            );
        }
        let touching = [sp(0, 5, 0), sp(5, 8, 0)];
        assert!(!check_nesting(
            &touching,
            &Nesting::Crossing {
                first: 0,
                second: 1
            }
        ));
        let crossing = [sp(0, 5, 0), sp(3, 8, 0)];
        assert!(check_nesting(
            &crossing,
            &Nesting::Crossing {
                first: 0,
                second: 1
            }
        ));
        assert!(
            !check_nesting(
                &crossing,
                &Nesting::Crossing {
                    first: 1,
                    second: 0
                }
            ),
            "exchanged"
        );
        // A forest returned for a crossing input: every parent it could name is refused.
        for parents in [[ROOT, ROOT], [ROOT, 0], [1, ROOT]] {
            let forest = Forest {
                spans: crossing.to_vec(),
                order: vec![0, 1],
                parents: parents.to_vec(),
                depths: vec![0, 0],
            };
            assert!(
                !check_nesting(&crossing, &Nesting::Laminar(forest)),
                "{parents:?}"
            );
        }
        assert!(!check_nesting(&spans[..5], &good));
        let mut relabelled = spans;
        relabelled[3] = sp(6, 9, 9);
        assert!(!check_nesting(&relabelled, &good));
    }

    #[test]
    fn permuting_the_intervals_permutes_the_answer_and_nothing_else() {
        let spans = [
            sp(0, 10, 1),
            sp(2, 5, 2),
            sp(6, 9, 2),
            sp(7, 8, 4),
            sp(12, 14, 1),
        ];
        let Nesting::Laminar(straight) = nest(&spans).unwrap() else {
            panic!("they nest")
        };
        let order = [3, 0, 4, 2, 1];
        let moved: Vec<Span> = order.iter().map(|&i| spans[i]).collect();
        let Nesting::Laminar(turned) = nest(&moved).unwrap() else {
            panic!("they nest")
        };
        for (new, &old) in order.iter().enumerate() {
            let parent = turned.parent(new).map(|p| order[p]);
            assert_eq!(parent, straight.parent(old));
            assert_eq!(turned.depth(new), straight.depth(old));
        }
        for p in 0..15 {
            let chain: Vec<usize> = turned.chain(p).iter().map(|&i| order[i]).collect();
            assert_eq!(chain, straight.chain(p));
        }
    }

    #[test]
    fn nesting_bytes_that_are_not_canonical_are_refused_with_the_field() {
        let spans = [sp(0, 10, 1), sp(2, 5, 2), sp(6, 9, 2)];
        let good = nest(&spans).unwrap().bytes();
        let unread = |bytes: &[u8]| {
            let (operation, why) = reason(Nesting::read(bytes).unwrap_err());
            assert_eq!(operation, "a nesting read from bytes");
            why
        };
        let build = |list: &[(u64, u64, u32, u64)]| {
            let mut b = b"span-forest 1\n".to_vec();
            b.extend((list.len() as u64).to_le_bytes());
            for (start, end, label, parent) in list {
                b.extend([start.to_le_bytes(), end.to_le_bytes()].concat());
                b.extend(label.to_le_bytes());
                b.extend(parent.to_le_bytes());
            }
            b
        };
        let root = u64::MAX;
        assert_eq!(build(&[(0, 10, 1, root), (2, 5, 2, 0), (6, 9, 2, 0)]), good);
        assert!(unread(b"span-forest 2\n").contains("header"));
        assert!(unread(b"span-crossing 1\n").contains("the bytes end inside the first index"));
        assert!(unread(&good[..good.len() - 1]).contains("105 bytes, where 3 intervals take 106"));
        assert!(unread(&build(&[(3, 3, 0, root)])).contains("interval 0 is [3, 3)"));
        assert!(unread(&build(&[(4, 3, 0, root)])).contains("interval 0 is [4, 3)"));
        assert!(unread(&build(&[(0, 4, 0, 1)])).contains("the parent of interval 0 is 1"));
        assert!(unread(&build(&[(0, 4, 0, root - 1)])).contains("not an index below 1"));
        assert_eq!(
            unread(&build(&[(0, 4, 0, 0)])),
            "an interval is its own ancestor"
        );
        assert_eq!(
            unread(&build(&[(0, 4, 0, 1), (0, 4, 0, 0)])),
            "an interval is its own ancestor"
        );
        assert_eq!(
            unread(&build(&[
                (0, 4, 0, root),
                (0, 4, 0, 2),
                (0, 4, 0, 3),
                (0, 4, 0, 1)
            ])),
            "an interval is its own ancestor"
        );
        let mut many = b"span-forest 1\n".to_vec();
        many.extend((MAX_SPANS as u64 + 1).to_le_bytes());
        assert!(unread(&many).contains("past MAX_SPANS"));
        let mut crossing = b"span-crossing 1\n".to_vec();
        crossing.extend([7u64.to_le_bytes(), 7u64.to_le_bytes()].concat());
        assert_eq!(
            Nesting::read(&crossing).unwrap(),
            Nesting::Crossing {
                first: 7,
                second: 7
            }
        );
        crossing.push(0);
        assert_eq!(unread(&crossing), "1 bytes follow the last field");
        // A forest that is well formed and untrue answers every question without a panic.
        let untrue = build(&[(0, 4, 0, 1), (6, 9, 0, 2), (20, 30, 5, root)]);
        let Nesting::Laminar(f) = Nesting::read(&untrue).unwrap() else {
            panic!("a forest")
        };
        assert_eq!(
            (f.depth(0), f.depth(1), f.depth(2)),
            (Some(2), Some(1), Some(0))
        );
        for p in 0..32 {
            assert!(f.chain(p).len() <= 3);
            let _ = f.innermost(p);
        }
        assert!(!check_nesting(
            &[sp(0, 4, 0), sp(6, 9, 0), sp(20, 30, 5)],
            &Nesting::Laminar(f)
        ));
        for at in 0..good.len() {
            let mut b = good.clone();
            b[at] ^= 0x01;
            if let Ok(nesting) = Nesting::read(&b) {
                assert_eq!(nesting.bytes(), b);
                assert!(!check_nesting(&spans, &nesting), "byte {at}");
            }
        }
    }

    #[test]
    fn the_checker_takes_neither_the_depths_nor_the_order_on_trust() {
        let spans = [
            sp(0, 10, 1),
            sp(2, 5, 2),
            sp(2, 5, 3),
            sp(6, 9, 2),
            sp(7, 8, 4),
            sp(12, 14, 1),
        ];
        let Nesting::Laminar(true_one) = nest(&spans).unwrap() else {
            panic!("they nest")
        };
        assert!(check_nesting(&spans, &Nesting::Laminar(true_one.clone())));
        // A depth changed with every parent left true: `depth` would then answer falsely.
        for i in 0..spans.len() {
            for wrong in [true_one.depths[i] + 1, true_one.depths[i] ^ 1, usize::MAX] {
                let mut forged = true_one.clone();
                forged.depths[i] = wrong;
                assert!(
                    !check_nesting(&spans, &Nesting::Laminar(forged)),
                    "the depth of {i} given as {wrong}"
                );
            }
        }
        let mut short = true_one.clone();
        short.depths.pop();
        assert!(!check_nesting(&spans, &Nesting::Laminar(short)));
        // The order changed with every parent left true: `innermost` and `chain` read it.
        assert_eq!(true_one.order, [0, 1, 2, 3, 4, 5]);
        let orders: [&[usize]; 7] = [
            &[0, 2, 1, 3, 4, 5], // two equal intervals, the later given first
            &[1, 0, 2, 3, 4, 5], // a later start first
            &[0, 1, 2, 4, 3, 5],
            &[0, 1, 2, 3, 4],       // one short
            &[0, 1, 2, 3, 4, 4],    // one twice
            &[0, 1, 2, 3, 4, 6],    // one past the last
            &[0, 1, 2, 3, 4, 5, 5], // one more
        ];
        for order in orders {
            let mut forged = true_one.clone();
            forged.order = order.to_vec();
            assert!(
                !check_nesting(&spans, &Nesting::Laminar(forged)),
                "{order:?}"
            );
        }
        // Longer spans and a shared start, so that the order by end is read too.
        let shared = [sp(0, 4, 0), sp(0, 9, 0), sp(0, 9, 1), sp(5, 9, 0)];
        let Nesting::Laminar(true_one) = nest(&shared).unwrap() else {
            panic!("they nest")
        };
        assert_eq!(true_one.order, [1, 2, 0, 3]);
        assert_eq!(true_one.depths, [2, 0, 1, 2]);
        assert!(check_nesting(&shared, &Nesting::Laminar(true_one.clone())));
        // An order that is still by start and wrong after it answers falsely: position 2 lies in
        // all of the first three, and the innermost is the short one, not the last one given.
        let mut forged = true_one.clone();
        forged.order = vec![0, 1, 2, 3];
        assert_eq!(
            (true_one.innermost(2), forged.innermost(2)),
            (Some(0), Some(2))
        );
        for order in [[0, 1, 2, 3], [2, 1, 0, 3], [1, 2, 3, 0], [1, 0, 2, 3]] {
            let mut forged = true_one.clone();
            forged.order = order.to_vec();
            assert!(
                !check_nesting(&shared, &Nesting::Laminar(forged)),
                "{order:?}"
            );
        }
    }

    #[cfg(target_pointer_width = "64")]
    #[test]
    fn each_value_holds_the_bytes_its_documentation_gives() {
        use std::mem::size_of;
        assert_eq!((size_of::<Span>(), size_of::<UnitIndex>()), (24, 56));
        let text = "aé€😀z".repeat(1000);
        let index = UnitIndex::new(&text, 64).unwrap();
        assert_eq!((index.marks(), index.marks.capacity()), (171, 171));
        let spans: Vec<Span> = (0..1000)
            .flat_map(|i| [sp(20 * i, 20 * i + 10, 1), sp(20 * i + 2, 20 * i + 5, 2)])
            .collect();
        // A cover: where each run ends, where its labels begin and one place more, and the labels.
        let held = cover(20_000, &spans).unwrap();
        assert_eq!((held.count(), held.labels.len()), (4000, 4000));
        assert_eq!(
            8 * held.ends.capacity() + 8 * held.firsts.capacity() + 4 * held.labels.capacity(),
            16 * held.count() + 8 + 4 * held.labels.len()
        );
        // A forest: 48 bytes an interval stay, the stack of the building being gone.
        let Nesting::Laminar(forest) = nest(&spans).unwrap() else {
            panic!("they nest")
        };
        assert_eq!(
            24 * forest.spans.capacity()
                + 8 * (forest.order.capacity()
                    + forest.parents.capacity()
                    + forest.depths.capacity()),
            48 * spans.len()
        );
    }

    #[test]
    fn many_labels_open_under_many_short_intervals_make_one_run() {
        // Every label stays open from end to end while short intervals of one of them come and
        // go: the set of labels never changes, so there is one run, and the cost of saying so
        // does not grow with the labels open at each short interval.
        let (labels, short) = (3000usize, 3000usize);
        let mut spans: Vec<Span> = (0..labels).map(|l| sp(0, 2 * short, l as u32)).collect();
        spans.extend((0..short).map(|i| sp(2 * i, 2 * i + 1, 7)));
        let one = cover(2 * short, &spans).unwrap();
        assert_eq!((one.count(), one.labels.len()), (1, labels));
        assert!(check_cover(2 * short, &spans, &one));
        // A label that closes and opens again at one position leaves the set as it was; one that
        // closes while another opens does not.
        let again = cover(6, &[sp(0, 6, 1), sp(0, 2, 2), sp(2, 4, 2), sp(4, 6, 3)]).unwrap();
        assert_eq!(runs(&again), [(0, 4, vec![1, 2]), (4, 6, vec![1, 3])]);
    }

    #[test]
    fn the_checker_of_a_cover_takes_no_more_intervals_than_the_method() {
        // The checker sorts a copy of the intervals, so it is held to the size the method is:
        // true at MAX_SPANS, and past it, where `cover` refuses, false.
        let one = cover(1, &[sp(0, 1, 0)]).unwrap();
        let mut many = vec![sp(0, 1, 0); MAX_SPANS];
        assert!(check_cover(1, &many, &one));
        many.push(sp(0, 1, 0));
        assert!(cover(1, &many).is_err());
        assert!(!check_cover(1, &many, &one));
    }

    #[test]
    fn a_text_of_the_same_bytes_is_the_callers_to_vouch_for() {
        // "éa" has as many bytes as "aé": the index of "aé" answers for "aé", and only
        // check_index tells.
        let index = UnitIndex::new("aé", 1).unwrap();
        assert!(!check_index("éa", &index));
        assert_eq!(index.convert("éa", 1, Unit::Scalar, Unit::Byte), Ok(1));
        let own = UnitIndex::new("éa", 1).unwrap();
        assert_eq!(own.convert("éa", 1, Unit::Scalar, Unit::Byte), Ok(2));
        // Where the marks are found not to fit while the text is read, it is refused.
        let ix = UnitIndex::new("aé€😀z", 4).unwrap();
        assert!(ix.convert("😀€éaz", 7, Unit::Byte, Unit::Scalar).is_err());
    }
}
