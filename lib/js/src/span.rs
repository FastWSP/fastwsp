//! The binding of `fastwsp::ground::span`.

use super::{count, frozen, indices_out, list, n, outside, record, refused, show, tuple, Out};
use fastwsp::ground::span;
use js_sys::Reflect;
use std::rc::Rc;
use wasm_bindgen::prelude::*;

/// A unit by its name: `"byte"`, `"scalar"` or `"utf16"`.
fn unit_of(name: &str) -> Out<span::Unit> {
    span::Unit::named(name).map_err(refused)
}

/// An array of `Span`s, or of records with `start`, `end` and `label`, as the crate's intervals.
fn spans_of(v: &JsValue) -> Out<Vec<span::Span>> {
    list(v, "spans")?
        .iter()
        .map(|item| {
            if !item.is_object() {
                return Err(outside("spans", format!("{} is not a span", show(item))));
            }
            let field = |name: &str| Reflect::get(item, &JsValue::from_str(name));
            span::Span::new(
                count(&field("start")?)?,
                count(&field("end")?)?,
                count(&field("label")?)?,
            )
            .map_err(refused)
        })
        .collect()
}

/// A text's three lengths and a sparse set of marks (SPAN-UNITS): `new UnitIndex(text, stride)`.
/// An offset counted in bytes of UTF-8 (`"byte"`), in scalar values (`"scalar"`) or in UTF-16
/// units (`"utf16"`, as a string is indexed) is converted to another unit, exactly, by
/// `convert(text, offset, source, target)`, the text being the one the index was built from. An
/// offset inside a character is refused with `OutsideDomain`, and `neighbours(text, offset,
/// unit)` gives the two boundaries beside it. Mark `k` is the first boundary at or after byte
/// `k * stride`; the stride changes the speed and the bytes, never an answer. Refused with
/// `OutsideDomain`: a stride of 0, and more than 2^20 marks. A lone surrogate in a string reaches
/// the index as U+FFFD, three bytes and one unit, so `length("utf16")` is the string's `length`
/// still. `bytes()`, `digest()` and `UnitIndex.read(data)` write it, name it and read it back.
#[wasm_bindgen(js_name = UnitIndex)]
pub struct JsUnitIndex(pub(crate) span::UnitIndex);

#[wasm_bindgen(js_class = UnitIndex)]
impl JsUnitIndex {
    #[wasm_bindgen(constructor)]
    pub fn new(text: &str, stride: JsValue) -> Out<JsUnitIndex> {
        span::UnitIndex::new(text, count(&stride)?)
            .map(JsUnitIndex)
            .map_err(refused)
    }

    /// The stride it was built with.
    #[wasm_bindgen(getter)]
    pub fn stride(&self) -> usize {
        self.0.stride()
    }

    /// How many marks it holds, the text's bytes over the stride, rounded down.
    #[wasm_bindgen(getter)]
    pub fn marks(&self) -> usize {
        self.0.marks()
    }

    /// The text's length in `unit`; `length("utf16")` is the string's `length`.
    pub fn length(
        &self,
        #[wasm_bindgen(unchecked_param_type = "\"byte\" | \"scalar\" | \"utf16\"")] unit: &str,
    ) -> Out<usize> {
        Ok(self.0.len(unit_of(unit)?))
    }

    /// The offset counted in `source`, as counted in `target`. Refused with `OutsideDomain`: an
    /// offset past the end, an offset inside a character (the reason gives the two boundaries
    /// beside it), a unit that is not one of the three, a text of another length in bytes, and a
    /// text the marks are found not to fit while it is read. Any other text is the caller's to
    /// vouch for, with `check_index`.
    pub fn convert(
        &self,
        text: &str,
        #[wasm_bindgen(unchecked_param_type = "number")] offset: JsValue,
        #[wasm_bindgen(unchecked_param_type = "\"byte\" | \"scalar\" | \"utf16\"")] source: &str,
        #[wasm_bindgen(unchecked_param_type = "\"byte\" | \"scalar\" | \"utf16\"")] target: &str,
    ) -> Out<usize> {
        self.0
            .convert(text, count(&offset)?, unit_of(source)?, unit_of(target)?)
            .map_err(refused)
    }

    /// The boundaries beside an offset, in `unit`, as an array of two: the last at or before it
    /// and the first at or after it, the offset twice when it is a boundary. Refused as `convert`
    /// is, except that an offset inside a character is answered.
    #[wasm_bindgen(unchecked_return_type = "[number, number]")]
    pub fn neighbours(
        &self,
        text: &str,
        #[wasm_bindgen(unchecked_param_type = "number")] offset: JsValue,
        #[wasm_bindgen(unchecked_param_type = "\"byte\" | \"scalar\" | \"utf16\"")] unit: &str,
    ) -> Out<JsValue> {
        self.0
            .neighbours(text, count(&offset)?, unit_of(unit)?)
            .map(|(lo, hi)| tuple(&[n(lo), n(hi)]))
            .map_err(refused)
    }

    /// The bytes: the line `span-units 1`, then the stride, the three lengths and the number of
    /// marks, then each mark's three offsets, every number 8 bytes, little-endian.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// The index whose bytes these are. Refused with `OutsideDomain`: bytes `bytes()` would not
    /// write; with `Overflow`: a number past 2^32 − 1. It reads structure: whether it is the
    /// index of a text is `checkIndex`'s question.
    pub fn read(data: &[u8]) -> Out<JsUnitIndex> {
        span::UnitIndex::read(data)
            .map(JsUnitIndex)
            .map_err(refused)
    }
}

/// Whether an index is the index of a text (SPAN-UNITS): its three lengths, its number of marks,
/// and each mark the first boundary at or after its byte. It reads the text's bytes once and
/// calls nothing that built the index.
#[wasm_bindgen]
pub fn span_check_index(text: &str, index: &JsUnitIndex) -> bool {
    span::check_index(text, &index.0)
}

/// A labelled interval (SPAN-COVER): `new Span(start, end, label)` is the half-open
/// `[start, end)`, which contains position `p` when `start <= p < end`, with a label, a whole
/// number below 2^32 whose meaning is the caller's. Refused with `OutsideDomain`: a start past
/// the end.
#[wasm_bindgen(js_name = Span)]
pub struct JsSpan(pub(crate) span::Span);

#[wasm_bindgen(js_class = Span)]
impl JsSpan {
    #[wasm_bindgen(constructor)]
    pub fn new(
        #[wasm_bindgen(unchecked_param_type = "number")] start: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] end: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] label: JsValue,
    ) -> Out<JsSpan> {
        span::Span::new(count(&start)?, count(&end)?, count(&label)?)
            .map(JsSpan)
            .map_err(refused)
    }

    /// Where it starts.
    #[wasm_bindgen(getter)]
    pub fn start(&self) -> usize {
        self.0.start()
    }

    /// Where it ends: the first position past it.
    #[wasm_bindgen(getter)]
    pub fn end(&self) -> usize {
        self.0.end()
    }

    /// Its label.
    #[wasm_bindgen(getter)]
    pub fn label(&self) -> u32 {
        self.0.label()
    }
}

#[wasm_bindgen(typescript_custom_section)]
const SPAN_RUN: &str = r#"
/** One run of a `Cover` (SPAN-COVER): the positions `[start, end)`, never empty, and `labels`, the
 * labels every one of them carries, in increasing order, empty for a gap. A record, as Rust's
 * `Run` is a struct. */
export type span_Run = { start: number; end: number; labels: readonly number[] };
"#;

/// A run as a `span_Run` record.
fn run_out(run: span::Run<'_>) -> Out<JsValue> {
    record(&[
        ("start", n(run.start())),
        ("end", n(run.end())),
        (
            "labels",
            frozen(run.labels().iter().map(|&label| JsValue::from(label))),
        ),
    ])
}

/// A sequence cut into maximal runs of a constant set of labels (SPAN-COVER), as `cover` gives
/// it: the runs are not empty, the first starts at 0, each starts where the one before ends, the
/// last ends at `length`, and two runs in a row never carry the same labels. `count` is the
/// number of runs, `run(i)` one of them (`undefined` past the last) and `runs()` all of them.
/// `bytes()`, `digest()` and `Cover.read(data)` write it, name it and read it back.
#[wasm_bindgen(js_name = Cover)]
pub struct JsCover(span::Cover);

#[wasm_bindgen(js_class = Cover)]
impl JsCover {
    /// The length of the sequence covered.
    #[wasm_bindgen(getter)]
    pub fn length(&self) -> usize {
        self.0.len()
    }

    /// How many runs it has.
    #[wasm_bindgen(getter)]
    pub fn count(&self) -> usize {
        self.0.count()
    }

    /// Run `i`, in order from 0, or `undefined` past the last.
    #[wasm_bindgen(unchecked_return_type = "span_Run | undefined")]
    pub fn run(&self, #[wasm_bindgen(unchecked_param_type = "number")] i: JsValue) -> Out<JsValue> {
        match self.0.run(count(&i)?) {
            Some(run) => run_out(run),
            None => Ok(JsValue::UNDEFINED),
        }
    }

    /// The runs, in order.
    #[wasm_bindgen(unchecked_return_type = "readonly span_Run[]")]
    pub fn runs(&self) -> Out<JsValue> {
        Ok(frozen(
            self.0.runs().map(run_out).collect::<Out<Vec<JsValue>>>()?,
        ))
    }

    /// The bytes: the line `span-cover 1`, the length and the number of runs, then each run's
    /// start, end and number of labels, 8 bytes each, and its labels, 4 bytes each.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// The cover whose bytes these are. Refused with `OutsideDomain`: bytes `bytes()` would not
    /// write; with `Overflow`: a number past 2^32 − 1. It reads structure: whether it is the
    /// cover of some spans is `checkCover`'s question.
    pub fn read(data: &[u8]) -> Out<JsCover> {
        span::Cover::read(data).map(JsCover).map_err(refused)
    }
}

/// The cover of a sequence of `length` positions by labelled spans (SPAN-COVER): its one
/// partition into maximal runs, each with the set of labels of the spans that contain its
/// positions, the gaps as runs with no label. The spans are an array of `Span`s, which may
/// overlap, repeat and come in any order. Refused with `OutsideDomain`: a span that ends past
/// `length`, more than 2^22 spans, and more than 2^22 labels summed over the runs.
#[wasm_bindgen]
pub fn span_cover(
    #[wasm_bindgen(unchecked_param_type = "number")] length: JsValue,
    #[wasm_bindgen(
        unchecked_param_type = "readonly (Span | { start: number; end: number; label: number })[]"
    )]
    spans: JsValue,
) -> Out<JsCover> {
    span::cover(count(&length)?, &spans_of(&spans)?)
        .map(JsCover)
        .map_err(refused)
}

/// Whether a cover is the cover of a sequence of `length` positions by these spans (SPAN-COVER).
/// It builds each label's union by sorting and merging, apart from the method that made the
/// cover, and tests that the runs lie inside those unions, tile the sequence, fill each union
/// exactly, and differ from run to run.
#[wasm_bindgen]
pub fn span_check_cover(
    #[wasm_bindgen(unchecked_param_type = "number")] length: JsValue,
    #[wasm_bindgen(
        unchecked_param_type = "readonly (Span | { start: number; end: number; label: number })[]"
    )]
    spans: JsValue,
    cover: &JsCover,
) -> Out<bool> {
    Ok(span::check_cover(
        count(&length)?,
        &spans_of(&spans)?,
        &cover.0,
    ))
}

/// What `nest` finds (SPAN-NEST). `kind` is `"laminar"` when the spans nest, and then `forest`
/// is their `Forest`; it is `"crossing"` when two of them cross, and then `crossing` is the pair
/// of their indices `[first, second]`, the first starting before the second, the second starting
/// inside the first and ending past it. The other of `forest` and `crossing` is `undefined`.
/// `bytes()`, `digest()` and `Nesting.read(data)` write it, name it and read it back.
#[wasm_bindgen(js_name = Nesting)]
pub struct JsNesting(Rc<span::Nesting>);

#[wasm_bindgen(js_class = Nesting)]
impl JsNesting {
    /// `"laminar"` or `"crossing"`.
    #[wasm_bindgen(getter)]
    pub fn kind(&self) -> String {
        match self.0.forest() {
            Some(_) => "laminar".into(),
            None => "crossing".into(),
        }
    }

    /// The forest, when the spans nest.
    #[wasm_bindgen(getter)]
    pub fn forest(&self) -> Option<JsForest> {
        self.0.forest().map(|_| JsForest(Rc::clone(&self.0)))
    }

    /// The crossing pair `[first, second]`, when two spans cross.
    #[wasm_bindgen(getter, unchecked_return_type = "[number, number] | undefined")]
    pub fn crossing(&self) -> JsValue {
        match self.0.crossing() {
            Some((first, second)) => tuple(&[n(first), n(second)]),
            None => JsValue::UNDEFINED,
        }
    }

    /// The bytes. A forest: the line `span-forest 1`, the number of spans, then each span's
    /// start, end, label and parent. A crossing: the line `span-crossing 1`, then the two
    /// indices.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// The nesting whose bytes these are. Refused with `OutsideDomain`: bytes `bytes()` would not
    /// write; with `Overflow`: a number past 2^32 − 1. It reads structure: whether it is true of
    /// some spans is `checkNesting`'s question.
    pub fn read(data: &[u8]) -> Out<JsNesting> {
        span::Nesting::read(data)
            .map(|nesting| JsNesting(Rc::new(nesting)))
            .map_err(refused)
    }
}

/// Spans that nest, as a forest (SPAN-NEST): `parent(i)` is the index of the innermost span that
/// contains span `i` (`undefined` for a root), `depth(i)` how many contain it, `span(i)` the span
/// as given, each `undefined` for an index that is no span. Of two equal spans the one given
/// later is the inner. `innermost(position)` is the innermost span that contains a position, and
/// `chain(position)` every span that contains it, outermost first. `length` is the number of
/// spans.
#[wasm_bindgen(js_name = Forest)]
pub struct JsForest(Rc<span::Nesting>);

impl JsForest {
    fn of(&self) -> Option<&span::Forest> {
        self.0.forest()
    }
}

#[wasm_bindgen(js_class = Forest)]
impl JsForest {
    /// How many spans it holds.
    #[wasm_bindgen(getter)]
    pub fn length(&self) -> usize {
        self.of().map_or(0, span::Forest::len)
    }

    /// Span `i`, as it was given, or `undefined` for an index that is no span.
    pub fn span(
        &self,
        #[wasm_bindgen(unchecked_param_type = "number")] i: JsValue,
    ) -> Out<Option<JsSpan>> {
        let i = count(&i)?;
        Ok(self.of().and_then(|forest| forest.span(i)).map(JsSpan))
    }

    /// The index of the innermost span that contains span `i`; `undefined` for a root.
    pub fn parent(
        &self,
        #[wasm_bindgen(unchecked_param_type = "number")] i: JsValue,
    ) -> Out<Option<usize>> {
        let i = count(&i)?;
        Ok(self.of().and_then(|forest| forest.parent(i)))
    }

    /// How many spans contain span `i`, 0 for a root.
    pub fn depth(
        &self,
        #[wasm_bindgen(unchecked_param_type = "number")] i: JsValue,
    ) -> Out<Option<usize>> {
        let i = count(&i)?;
        Ok(self.of().and_then(|forest| forest.depth(i)))
    }

    /// The index of the innermost span that contains `position`, or `undefined`.
    pub fn innermost(
        &self,
        #[wasm_bindgen(unchecked_param_type = "number")] position: JsValue,
    ) -> Out<Option<usize>> {
        let position = count(&position)?;
        Ok(self.of().and_then(|forest| forest.innermost(position)))
    }

    /// Every span that contains `position`, outermost first.
    #[wasm_bindgen(unchecked_return_type = "number[]")]
    pub fn chain(
        &self,
        #[wasm_bindgen(unchecked_param_type = "number")] position: JsValue,
    ) -> Out<JsValue> {
        let position = count(&position)?;
        Ok(indices_out(
            &self
                .of()
                .map_or_else(Vec::new, |forest| forest.chain(position)),
        ))
    }
}

/// Whether spans nest (SPAN-NEST): a `Nesting` holding the forest, when any two of them are
/// disjoint or one lies inside the other, and otherwise two that cross. Two spans that only
/// touch do not cross; two with one end in common nest. Refused with `OutsideDomain`: an empty
/// span, which contains no position, and more than 2^22 spans.
#[wasm_bindgen]
pub fn span_nest(
    #[wasm_bindgen(
        unchecked_param_type = "readonly (Span | { start: number; end: number; label: number })[]"
    )]
    spans: JsValue,
) -> Out<JsNesting> {
    span::nest(&spans_of(&spans)?)
        .map(|nesting| JsNesting(Rc::new(nesting)))
        .map_err(refused)
}

/// Whether a nesting is true of these spans (SPAN-NEST). A crossing: the two indices are spans
/// of the input and truly cross. A forest: it holds exactly these spans, each parent contains
/// its child, and the children of each parent, and the roots, do not overlap.
#[wasm_bindgen]
pub fn span_check_nesting(
    #[wasm_bindgen(
        unchecked_param_type = "readonly (Span | { start: number; end: number; label: number })[]"
    )]
    spans: JsValue,
    nesting: &JsNesting,
) -> Out<bool> {
    Ok(span::check_nesting(&spans_of(&spans)?, &nesting.0))
}
