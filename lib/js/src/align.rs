//! The binding of `fastwsp::ground::align`.

use super::{count, exact_out, frozen, list, outside, refused, s, show, tally, Out};
use fastwsp::ground::align;
use js_sys::Array;
use wasm_bindgen::prelude::*;

/// Tokens: an array of texts, each carried whole. A JavaScript text that holds a lone surrogate
/// has no UTF-8 form: carried as it stands it would become U+FFFD, and two different tokens would
/// be one. So a token is written back and compared with what was given, and one that does not
/// come back the same is refused as `OutsideDomain`.
fn align_tokens(v: &JsValue) -> Out<Vec<String>> {
    list(v, "tokens")?
        .iter()
        .enumerate()
        .map(|(at, token)| match token.as_string() {
            Some(text) if s(&text) == *token => Ok(text),
            Some(_) => Err(outside(
                "tokens",
                format!(
                    "token {at} holds a lone surrogate, which has no UTF-8 form, so it would be \
                     read as another text"
                ),
            )),
            None => Err(outside("tokens", format!("{} is not a text", show(token)))),
        })
        .collect()
}

/// The core's own refusal of a table too large, asked before a token is copied into this
/// module's memory, which never shrinks. Where both arguments are arrays and `cells` is a count,
/// and `(first.length + 1) * (second.length + 1)` is past `cells` (or past `limit`), the core is
/// called on tokens that hold nothing, `()`, of the same lengths: they take no memory, and the
/// refusal is the core's, word for word. Anything else is left to the call itself.
fn refuse_first<R>(
    first: &JsValue,
    second: &JsValue,
    cells: &JsValue,
    limit: u64,
    call: impl FnOnce(&[()], &[()], u64) -> Result<R, fastwsp::Error>,
) -> Out<()> {
    let length =
        |v: &JsValue| Array::is_array(v).then(|| u64::from(v.unchecked_ref::<Array>().length()));
    let (Some(m), Some(n), Ok(stated)) = (length(first), length(second), count::<u64>(cells))
    else {
        return Ok(());
    };
    let fits = (m + 1)
        .checked_mul(n + 1)
        .is_some_and(|size| size <= stated.min(limit));
    if fits {
        return Ok(());
    }
    let none = |k: u64| vec![(); usize::try_from(k).unwrap_or(usize::MAX)];
    match call(&none(m), &none(n), stated) {
        Err(e) => Err(refused(e)),
        Ok(_) => Ok(()),
    }
}

/// A kind by its word.
fn kind_of(v: &JsValue) -> Out<align::Kind> {
    let word = v.as_string();
    [align::Kind::Edit, align::Kind::Diff]
        .into_iter()
        .find(|kind| word.as_deref() == Some(kind.name()))
        .ok_or_else(|| {
            outside(
                "a script",
                format!("{} is not a kind: edit or diff", show(v)),
            )
        })
}

/// A step by its word.
fn step_of(v: &JsValue) -> Out<align::Step> {
    let word = v.as_string();
    [
        align::Step::Keep,
        align::Step::Substitute,
        align::Step::Delete,
        align::Step::Insert,
    ]
    .into_iter()
    .find(|step| word.as_deref() == Some(step.name()))
    .ok_or_else(|| {
        outside(
            "a script",
            format!(
                "{} is not a step: keep, substitute, delete or insert",
                show(v)
            ),
        )
    })
}

/// The steps that turn a first token sequence into a second, as runs of one step (ALIGN-EDIT,
/// ALIGN-DIFF). It holds no token: `check` reads it against the two sequences. A count is a
/// number, or a `BigInt` past 2⁵³ − 1. Wherever tokens are taken, here and in the five functions,
/// a string that holds a lone surrogate is refused as `OutsideDomain`: it has no UTF-8 form and
/// would be read as another text.
#[wasm_bindgen(js_name = Script)]
pub struct JsScript(align::Script);

#[wasm_bindgen(js_class = Script)]
impl JsScript {
    /// `new Script(kind, runs)` takes the kind, `"edit"` or `"diff"`, and an array of
    /// `[step, count]`, the step one of `"keep"`, `"substitute"`, `"delete"` and `"insert"`;
    /// neighbouring runs of one step are joined. Refused with `OutsideDomain`: an unknown word, a
    /// count of 0, a substitution under `"diff"`; with `Overflow`: a joined run, a length or the
    /// cost past 2⁶⁴ − 1.
    #[wasm_bindgen(constructor)]
    pub fn new(
        kind: JsValue,
        #[wasm_bindgen(unchecked_param_type = "readonly (readonly [string, number | bigint])[]")]
        runs: JsValue,
    ) -> Out<JsScript> {
        let kind = kind_of(&kind)?;
        let runs = list(&runs, "a script's runs")?
            .iter()
            .map(|run| match list(run, "a script's run")?.as_slice() {
                [step, n] => Ok((step_of(step)?, count(n)?)),
                _ => Err(outside(
                    "a script",
                    format!("{} is not a run: a step and a count", show(run)),
                )),
            })
            .collect::<Out<Vec<_>>>()?;
        align::Script::new(kind, &runs)
            .map(JsScript)
            .map_err(refused)
    }

    /// The script this text writes. Only a script's canonical text is read: any other is refused
    /// with `GrammarError`, every wrong line named.
    pub fn read(text: &str) -> Out<JsScript> {
        align::Script::read(text).map(JsScript).map_err(refused)
    }

    /// Which steps it may hold: `"edit"`, all four, or `"diff"`, no substitution.
    #[wasm_bindgen(getter, unchecked_return_type = "\"edit\" | \"diff\"")]
    pub fn kind(&self) -> JsValue {
        s(self.0.kind().name())
    }

    /// The runs, in order, each `[step, count]`.
    #[wasm_bindgen(
        getter,
        unchecked_return_type = "readonly (readonly [string, number | bigint])[]"
    )]
    pub fn runs(&self) -> JsValue {
        frozen(
            self.0
                .runs()
                .iter()
                .map(|(step, n)| frozen([s(step.name()), tally(*n)])),
        )
    }

    /// The tokens kept. Under `"diff"` they are a common subsequence of the two sequences.
    #[wasm_bindgen(getter, unchecked_return_type = "number | bigint")]
    pub fn kept(&self) -> JsValue {
        tally(self.0.kept())
    }

    /// The tokens substituted.
    #[wasm_bindgen(getter, unchecked_return_type = "number | bigint")]
    pub fn substituted(&self) -> JsValue {
        tally(self.0.substituted())
    }

    /// The tokens deleted from the first sequence.
    #[wasm_bindgen(getter, unchecked_return_type = "number | bigint")]
    pub fn deleted(&self) -> JsValue {
        tally(self.0.deleted())
    }

    /// The tokens inserted from the second sequence.
    #[wasm_bindgen(getter, unchecked_return_type = "number | bigint")]
    pub fn inserted(&self) -> JsValue {
        tally(self.0.inserted())
    }

    /// The cost: the substitutions, deletions and insertions together.
    #[wasm_bindgen(getter, unchecked_return_type = "number | bigint")]
    pub fn cost(&self) -> JsValue {
        tally(self.0.cost())
    }

    /// The length of the first sequence it reads.
    #[wasm_bindgen(getter, js_name = firstLen, unchecked_return_type = "number | bigint")]
    pub fn first_len(&self) -> JsValue {
        tally(self.0.first_len())
    }

    /// The length of the second sequence it writes.
    #[wasm_bindgen(getter, js_name = secondLen, unchecked_return_type = "number | bigint")]
    pub fn second_len(&self) -> JsValue {
        tally(self.0.second_len())
    }

    /// Its text, in the one canonical form.
    pub fn text(&self) -> String {
        self.0.text()
    }

    /// Its bytes: its text, UTF-8.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// Check the script against two token sequences, in one pass: it returns where the script
    /// turns `first` into `second`, which proves that its cost is reached, not that none is
    /// less. Refused with `OutsideDomain`: a length that is not the sequence's, a kept token over
    /// two unequal tokens, a substitution over two equal ones.
    pub fn check(
        &self,
        #[wasm_bindgen(unchecked_param_type = "readonly string[]")] first: JsValue,
        #[wasm_bindgen(unchecked_param_type = "readonly string[]")] second: JsValue,
    ) -> Out<()> {
        self.0
            .check(&align_tokens(&first)?, &align_tokens(&second)?)
            .map_err(refused)
    }
}

/// The fewest substitutions, deletions and insertions that turn `first` into `second`
/// (ALIGN-EDIT), tokens compared whole: a number, or a `BigInt` past 2⁵³ − 1. Refused with
/// `OutsideDomain`, before any work, where `(first.length + 1) * (second.length + 1)` is more
/// than `cells`.
#[wasm_bindgen(unchecked_return_type = "number | bigint")]
pub fn align_edit_distance(
    #[wasm_bindgen(unchecked_param_type = "readonly string[]")] first: JsValue,
    #[wasm_bindgen(unchecked_param_type = "readonly string[]")] second: JsValue,
    #[wasm_bindgen(unchecked_param_type = "number | bigint")] cells: JsValue,
) -> Out<JsValue> {
    refuse_first(
        &first,
        &second,
        &cells,
        u64::MAX,
        align::edit_distance::<()>,
    )?;
    align::edit_distance(
        &align_tokens(&first)?,
        &align_tokens(&second)?,
        count(&cells)?,
    )
    .map(tally)
    .map_err(refused)
}

/// The least script of substitutions, deletions and insertions that turns `first` into `second`
/// (ALIGN-EDIT): of several, the one read back from the end of the table, a kept token before a
/// substitution before a deletion before an insertion. Refused with `OutsideDomain`, before any
/// work, where the table has more than `cells` cells, or more than 67,108,864.
#[wasm_bindgen]
pub fn align_edit_script(
    #[wasm_bindgen(unchecked_param_type = "readonly string[]")] first: JsValue,
    #[wasm_bindgen(unchecked_param_type = "readonly string[]")] second: JsValue,
    #[wasm_bindgen(unchecked_param_type = "number | bigint")] cells: JsValue,
) -> Out<JsScript> {
    refuse_first(
        &first,
        &second,
        &cells,
        align::MAX_CELLS,
        align::edit_script::<()>,
    )?;
    align::edit_script(
        &align_tokens(&first)?,
        &align_tokens(&second)?,
        count(&cells)?,
    )
    .map(JsScript)
    .map_err(refused)
}

/// The edit distance of a hypothesis from a reference, over the reference's length (ALIGN-EDIT),
/// as exact text: what is called the word error rate when the tokens are words. It can pass 1.
/// Refused with `OutsideDomain`: more than `cells` cells, or an empty reference.
#[wasm_bindgen(unchecked_return_type = "string")]
pub fn align_error_rate(
    #[wasm_bindgen(unchecked_param_type = "readonly string[]")] reference: JsValue,
    #[wasm_bindgen(unchecked_param_type = "readonly string[]")] hypothesis: JsValue,
    #[wasm_bindgen(unchecked_param_type = "number | bigint")] cells: JsValue,
) -> Out<JsValue> {
    refuse_first(
        &reference,
        &hypothesis,
        &cells,
        u64::MAX,
        align::error_rate::<()>,
    )?;
    align::error_rate(
        &align_tokens(&reference)?,
        &align_tokens(&hypothesis)?,
        count(&cells)?,
    )
    .map(|rate| exact_out(&rate))
    .map_err(refused)
}

/// The length of the longest common subsequence of two token sequences (ALIGN-DIFF): a number, or
/// a `BigInt` past 2⁵³ − 1. Refused with `OutsideDomain`, before any work, where the table has
/// more than `cells` cells.
#[wasm_bindgen(unchecked_return_type = "number | bigint")]
pub fn align_common_length(
    #[wasm_bindgen(unchecked_param_type = "readonly string[]")] first: JsValue,
    #[wasm_bindgen(unchecked_param_type = "readonly string[]")] second: JsValue,
    #[wasm_bindgen(unchecked_param_type = "number | bigint")] cells: JsValue,
) -> Out<JsValue> {
    refuse_first(
        &first,
        &second,
        &cells,
        u64::MAX,
        align::common_length::<()>,
    )?;
    align::common_length(
        &align_tokens(&first)?,
        &align_tokens(&second)?,
        count(&cells)?,
    )
    .map(tally)
    .map_err(refused)
}

/// A shortest script of deletions and insertions only that turns `first` into `second`
/// (ALIGN-DIFF): its kept tokens are a longest common subsequence. Refused with `OutsideDomain`,
/// before any work, where the table has more than `cells` cells, or more than 67,108,864.
#[wasm_bindgen]
pub fn align_diff_script(
    #[wasm_bindgen(unchecked_param_type = "readonly string[]")] first: JsValue,
    #[wasm_bindgen(unchecked_param_type = "readonly string[]")] second: JsValue,
    #[wasm_bindgen(unchecked_param_type = "number | bigint")] cells: JsValue,
) -> Out<JsScript> {
    refuse_first(
        &first,
        &second,
        &cells,
        align::MAX_CELLS,
        align::diff_script::<()>,
    )?;
    align::diff_script(
        &align_tokens(&first)?,
        &align_tokens(&second)?,
        count(&cells)?,
    )
    .map(JsScript)
    .map_err(refused)
}

/// The core's own refusal of an overlap too large, asked before a token is copied into this
/// module's memory, as `refuse_first` asks it of a table: where both arguments are arrays and the
/// width or the count of windows is refused, the core is called on tokens that hold nothing, `()`,
/// of the same lengths, and its refusal is given word for word. Anything else is left to the call.
fn overlap_first(first: &JsValue, second: &JsValue, width: u64, cells: u64) -> Out<()> {
    let length =
        |v: &JsValue| Array::is_array(v).then(|| u64::from(v.unchecked_ref::<Array>().length()));
    let (Some(m), Some(n)) = (length(first), length(second)) else {
        return Ok(());
    };
    let short = width.saturating_sub(1);
    let windows = u128::from(m.saturating_sub(short)) + u128::from(n.saturating_sub(short));
    let fits = width > 0
        && windows <= u128::from(align::MAX_WINDOWS)
        && windows * u128::from(width) <= u128::from(cells);
    if fits {
        return Ok(());
    }
    let none = |k: u64| vec![(); usize::try_from(k).unwrap_or(usize::MAX)];
    match align::overlap::<()>(&none(m), &none(n), width, cells) {
        Err(e) => Err(refused(e)),
        Ok(_) => Ok(()),
    }
}

/// Every maximal shared run of at least a least length between two token sequences
/// (ALIGN-COMMON-RUN), with the two lengths. `new SharedRuns(least, firstLen, secondLen, runs)`
/// takes an array of `[i, j, l]`: the tokens `first[i]` to `first[i + l - 1]` equal `second[j]`
/// to `second[j + l - 1]` one by one. A count is a number, or a `BigInt` past 2⁵³ − 1. Refused
/// with `OutsideDomain`: a least length of 0, more than 1,048,576 runs, a run shorter than the
/// least length or ending past its sequence, runs not strictly increasing by `[i, j]`; with
/// `Overflow`: a run's end past 2⁶⁴ − 1. It holds no token: `check` reads it against the two
/// sequences.
#[wasm_bindgen(js_name = SharedRuns)]
pub struct JsSharedRuns(pub(crate) align::SharedRuns);

/// The class of a value of shared runs.
pub(crate) fn shared_runs(value: align::SharedRuns) -> JsSharedRuns {
    JsSharedRuns(value)
}

#[wasm_bindgen(js_class = SharedRuns)]
impl JsSharedRuns {
    /// `new SharedRuns(least, firstLen, secondLen, runs)`, held to the one canonical form.
    #[wasm_bindgen(constructor)]
    pub fn new(
        #[wasm_bindgen(unchecked_param_type = "number | bigint")] least: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number | bigint")] first_len: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number | bigint")] second_len: JsValue,
        #[wasm_bindgen(
            unchecked_param_type = "readonly (readonly [number | bigint, number | bigint, number | bigint])[]"
        )]
        runs: JsValue,
    ) -> Out<JsSharedRuns> {
        let runs = list(&runs, "shared runs")?
            .iter()
            .map(|run| match list(run, "a shared run")?.as_slice() {
                [i, j, l] => Ok((count(i)?, count(j)?, count(l)?)),
                _ => Err(outside(
                    "shared runs",
                    format!("{} is not a run: two positions and a length", show(run)),
                )),
            })
            .collect::<Out<Vec<_>>>()?;
        align::SharedRuns::new(
            count(&least)?,
            count(&first_len)?,
            count(&second_len)?,
            &runs,
        )
        .map(shared_runs)
        .map_err(refused)
    }

    /// The shared runs this text writes. Only the canonical text is read: any other is refused
    /// with `GrammarError`, every wrong line named.
    pub fn read(text: &str) -> Out<JsSharedRuns> {
        align::SharedRuns::read(text)
            .map(shared_runs)
            .map_err(refused)
    }

    /// The least length of a run listed.
    #[wasm_bindgen(getter, unchecked_return_type = "number | bigint")]
    pub fn least(&self) -> JsValue {
        tally(self.0.least())
    }

    /// The length of the first sequence.
    #[wasm_bindgen(getter, js_name = firstLen, unchecked_return_type = "number | bigint")]
    pub fn first_len(&self) -> JsValue {
        tally(self.0.first_len())
    }

    /// The length of the second sequence.
    #[wasm_bindgen(getter, js_name = secondLen, unchecked_return_type = "number | bigint")]
    pub fn second_len(&self) -> JsValue {
        tally(self.0.second_len())
    }

    /// The runs, each `[i, j, l]`, strictly increasing by `[i, j]`.
    #[wasm_bindgen(
        getter,
        unchecked_return_type = "readonly (readonly [number | bigint, number | bigint, number | bigint])[]"
    )]
    pub fn runs(&self) -> JsValue {
        frozen(
            self.0
                .runs()
                .iter()
                .map(|&(i, j, l)| frozen([tally(i), tally(j), tally(l)])),
        )
    }

    /// The number of runs.
    #[wasm_bindgen(getter, unchecked_return_type = "number | bigint")]
    pub fn count(&self) -> JsValue {
        tally(self.0.count())
    }

    /// The greatest length of a run, 0 where there is none.
    #[wasm_bindgen(getter, unchecked_return_type = "number | bigint")]
    pub fn longest(&self) -> JsValue {
        tally(self.0.longest())
    }

    /// The sum of `l - width + 1` over the runs of at least `width` tokens: for `width` at least
    /// the least length, the number of position pairs that hold the same window of `width`
    /// tokens. Refused with `OutsideDomain`: a width of 0 or below the least length; with
    /// `Overflow`: a sum past 2⁶⁴ − 1.
    #[wasm_bindgen(js_name = windowPairs, unchecked_return_type = "number | bigint")]
    pub fn window_pairs(
        &self,
        #[wasm_bindgen(unchecked_param_type = "number | bigint")] width: JsValue,
    ) -> Out<JsValue> {
        self.0
            .window_pairs(count(&width)?)
            .map(tally)
            .map_err(refused)
    }

    /// Its text, in the one canonical form.
    pub fn text(&self) -> String {
        self.0.text()
    }

    /// Its bytes: its text, UTF-8.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// Check the runs against two token sequences, by comparison: it returns where every run
    /// listed is a shared run of the two that cannot be extended on either side. It proves each
    /// run listed, not that none is missing. Refused with `OutsideDomain`: a length that is not
    /// the sequence's, an unequal pair inside a run, a run that can be extended on either side.
    pub fn check(
        &self,
        #[wasm_bindgen(unchecked_param_type = "readonly string[]")] first: JsValue,
        #[wasm_bindgen(unchecked_param_type = "readonly string[]")] second: JsValue,
    ) -> Out<()> {
        self.0
            .check(&align_tokens(&first)?, &align_tokens(&second)?)
            .map_err(refused)
    }
}

/// The exact overlap of two token sequences' sets of windows of one width (ALIGN-RESEMBLANCE):
/// `new Overlap(width, firstLen, secondLen, firstDistinct, secondDistinct, shared, pairs)`, the
/// different windows of each sequence, those in both and the position pairs that hold equal
/// windows. A count is a number, or a `BigInt` past 2⁵³ − 1; a ratio is exact text. Refused with
/// `OutsideDomain`: counts outside the one canonical form; with `Overflow`: the windows of either
/// sequence past 2⁶⁴ − 1.
#[wasm_bindgen(js_name = Overlap)]
pub struct JsOverlap(pub(crate) align::Overlap);

/// The class of an overlap.
pub(crate) fn overlap_of(value: align::Overlap) -> JsOverlap {
    JsOverlap(value)
}

#[wasm_bindgen(js_class = Overlap)]
impl JsOverlap {
    /// `new Overlap(width, firstLen, secondLen, firstDistinct, secondDistinct, shared, pairs)`,
    /// held to the one canonical form.
    #[wasm_bindgen(constructor)]
    pub fn new(
        #[wasm_bindgen(unchecked_param_type = "number | bigint")] width: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number | bigint")] first_len: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number | bigint")] second_len: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number | bigint")] first_distinct: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number | bigint")] second_distinct: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number | bigint")] shared: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number | bigint")] pairs: JsValue,
    ) -> Out<JsOverlap> {
        align::Overlap::new(
            count(&width)?,
            count(&first_len)?,
            count(&second_len)?,
            count(&first_distinct)?,
            count(&second_distinct)?,
            count(&shared)?,
            count(&pairs)?,
        )
        .map(overlap_of)
        .map_err(refused)
    }

    /// The overlap this text writes. Only the canonical text is read: any other is refused with
    /// `GrammarError`, every wrong line named.
    pub fn read(text: &str) -> Out<JsOverlap> {
        align::Overlap::read(text).map(overlap_of).map_err(refused)
    }

    /// The width of a window.
    #[wasm_bindgen(getter, unchecked_return_type = "number | bigint")]
    pub fn width(&self) -> JsValue {
        tally(self.0.width())
    }

    /// The length of the first sequence.
    #[wasm_bindgen(getter, js_name = firstLen, unchecked_return_type = "number | bigint")]
    pub fn first_len(&self) -> JsValue {
        tally(self.0.first_len())
    }

    /// The length of the second sequence.
    #[wasm_bindgen(getter, js_name = secondLen, unchecked_return_type = "number | bigint")]
    pub fn second_len(&self) -> JsValue {
        tally(self.0.second_len())
    }

    /// The first sequence's windows, 0 where it is shorter than the width.
    #[wasm_bindgen(getter, js_name = firstWindows, unchecked_return_type = "number | bigint")]
    pub fn first_windows(&self) -> JsValue {
        tally(self.0.first_windows())
    }

    /// The second sequence's windows, 0 where it is shorter than the width.
    #[wasm_bindgen(getter, js_name = secondWindows, unchecked_return_type = "number | bigint")]
    pub fn second_windows(&self) -> JsValue {
        tally(self.0.second_windows())
    }

    /// The number of different windows of the first sequence.
    #[wasm_bindgen(getter, js_name = firstDistinct, unchecked_return_type = "number | bigint")]
    pub fn first_distinct(&self) -> JsValue {
        tally(self.0.first_distinct())
    }

    /// The number of different windows of the second sequence.
    #[wasm_bindgen(getter, js_name = secondDistinct, unchecked_return_type = "number | bigint")]
    pub fn second_distinct(&self) -> JsValue {
        tally(self.0.second_distinct())
    }

    /// The number of different windows found in both sequences.
    #[wasm_bindgen(getter, unchecked_return_type = "number | bigint")]
    pub fn shared(&self) -> JsValue {
        tally(self.0.shared())
    }

    /// The number of different windows of either sequence.
    #[wasm_bindgen(getter, unchecked_return_type = "number | bigint")]
    pub fn either(&self) -> JsValue {
        tally(self.0.either())
    }

    /// The number of position pairs at which the two sequences hold the same window.
    #[wasm_bindgen(getter, unchecked_return_type = "number | bigint")]
    pub fn pairs(&self) -> JsValue {
        tally(self.0.pairs())
    }

    /// The resemblance, the shared windows over the windows of either sequence, as exact text.
    /// Refused with `OutsideDomain` where neither sequence has a window.
    #[wasm_bindgen(unchecked_return_type = "string")]
    pub fn resemblance(&self) -> Out<JsValue> {
        self.0.resemblance().map(|r| exact_out(&r)).map_err(refused)
    }

    /// The containment of the first sequence in the second, the shared windows over the first's
    /// different windows, as exact text. Refused with `OutsideDomain` where the first has no
    /// window.
    #[wasm_bindgen(js_name = firstContained, unchecked_return_type = "string")]
    pub fn first_contained(&self) -> Out<JsValue> {
        self.0
            .first_contained()
            .map(|r| exact_out(&r))
            .map_err(refused)
    }

    /// The containment of the second sequence in the first, as exact text. Refused with
    /// `OutsideDomain` where the second has no window.
    #[wasm_bindgen(js_name = secondContained, unchecked_return_type = "string")]
    pub fn second_contained(&self) -> Out<JsValue> {
        self.0
            .second_contained()
            .map(|r| exact_out(&r))
            .map_err(refused)
    }

    /// Its text, in the one canonical form.
    pub fn text(&self) -> String {
        self.0.text()
    }

    /// Its bytes: its text, UTF-8.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// Check the overlap against two token sequences by a direct count by equality alone: it
    /// returns where all four counts are the ones found. Refused with `OutsideDomain`: a length
    /// that is not the sequence's; `(firstWindows + secondWindows)² × width` more than `cells`; a
    /// count that differs.
    pub fn check(
        &self,
        #[wasm_bindgen(unchecked_param_type = "readonly string[]")] first: JsValue,
        #[wasm_bindgen(unchecked_param_type = "readonly string[]")] second: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number | bigint")] cells: JsValue,
    ) -> Out<()> {
        self.0
            .check(
                &align_tokens(&first)?,
                &align_tokens(&second)?,
                count(&cells)?,
            )
            .map_err(refused)
    }

    /// Check `pairs` against shared runs of the same two sequences, reading no token: it returns
    /// where it is their `windowPairs` at this width. Refused with `OutsideDomain`: lengths that
    /// differ, a least length past the width, or `pairs` that is not the runs' count.
    #[wasm_bindgen(js_name = checkRuns)]
    pub fn check_runs(&self, runs: &JsSharedRuns) -> Out<()> {
        self.0.check_runs(&runs.0).map_err(refused)
    }
}

/// Every maximal shared run of at least `least` tokens between `first` and `second`
/// (ALIGN-COMMON-RUN), in order of the two positions, tokens compared whole. Refused with
/// `OutsideDomain`: a least length of 0; then, before any work, where
/// `(first.length + 1) * (second.length + 1)` is more than `cells`; more than 1,048,576 runs.
#[wasm_bindgen]
pub fn align_common_runs(
    #[wasm_bindgen(unchecked_param_type = "readonly string[]")] first: JsValue,
    #[wasm_bindgen(unchecked_param_type = "readonly string[]")] second: JsValue,
    #[wasm_bindgen(unchecked_param_type = "number | bigint")] least: JsValue,
    #[wasm_bindgen(unchecked_param_type = "number | bigint")] cells: JsValue,
) -> Out<JsSharedRuns> {
    let least = count(&least)?;
    refuse_first(&first, &second, &cells, u64::MAX, |a, b, limit| {
        align::common_runs::<()>(a, b, least, limit)
    })?;
    align::common_runs(
        &align_tokens(&first)?,
        &align_tokens(&second)?,
        least,
        count(&cells)?,
    )
    .map(shared_runs)
    .map_err(refused)
}

/// The exact overlap of the two sequences' sets of windows of `width` tokens
/// (ALIGN-RESEMBLANCE), counted from the whole of both. Refused with `OutsideDomain`: a width of
/// 0; then, before any work, the windows of both sequences times the width more than `cells`, or
/// more than 4,194,304 windows.
#[wasm_bindgen]
pub fn align_overlap(
    #[wasm_bindgen(unchecked_param_type = "readonly string[]")] first: JsValue,
    #[wasm_bindgen(unchecked_param_type = "readonly string[]")] second: JsValue,
    #[wasm_bindgen(unchecked_param_type = "number | bigint")] width: JsValue,
    #[wasm_bindgen(unchecked_param_type = "number | bigint")] cells: JsValue,
) -> Out<JsOverlap> {
    let (width, cells) = (count(&width)?, count(&cells)?);
    overlap_first(&first, &second, width, cells)?;
    align::overlap(
        &align_tokens(&first)?,
        &align_tokens(&second)?,
        width,
        cells,
    )
    .map(overlap_of)
    .map_err(refused)
}
