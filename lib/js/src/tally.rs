//! The binding of `fastwsp::ground::tally`.
//!
//! A `u64` goes out through the one helper every fold's counts use: a number while it is a safe
//! integer, a `BigInt` past 2⁵³ − 1.

use super::{
    count, exact, exact_out, frozen, list, outside, overflow, refused, show, signed, strings,
    JsLogLikelihood, Out, Rational,
};
use fastwsp::ground::tally as core;
use wasm_bindgen::prelude::*;

/// A list of marks: each a text, or `null` for a cut.
fn marks(v: &JsValue) -> Out<Vec<Option<String>>> {
    const WHAT: &str = "the marks";
    list(v, WHAT)?
        .iter()
        .map(|t| {
            if t.is_null() || t.is_undefined() {
                return Ok(None);
            }
            t.as_string()
                .map(Some)
                .ok_or_else(|| outside(WHAT, format!("{} is not a text or null", show(t))))
        })
        .collect()
}

/// Tokens with their counts, as frozen `[token, count]` pairs.
fn counted(items: &[(String, u64)]) -> JsValue {
    frozen(
        items
            .iter()
            .map(|(token, n)| frozen([JsValue::from_str(token), super::tally(*n)])),
    )
}

/// The ordered pairs of tokens within a reach (TALLY-PAIRS), as a fold that can be cut anywhere
/// and merged. `new PairFold(reach, budget)` is the empty fold: a reach from 1 to 1024, and a
/// budget of entries, an entry being a distinct token or a distinct pair. `push(tokens)` takes an
/// array of strings, each of at most 65,535 bytes of UTF-8, whole or not at all; `cut()` marks a
/// place no pair crosses; `merge(other)` adds the fold of what follows and counts the pairs
/// across the join. A call that would pass the budget throws `BudgetSpent` and the fold is as it
/// was. `pair(first, second)` is how often `second` followed `first` within the reach. `bytes()`
/// is the fold's one byte form, `digest()` its SHA-256, and `PairFold.read(bytes, budget)` reads
/// it back: a check of form, not of truth, which is `checkPairs`'s. A count is a number while it
/// is a safe integer and a `BigInt` past it. `free()` the fold when done.
#[wasm_bindgen(js_name = PairFold)]
pub struct JsPairFold(core::PairFold);

#[wasm_bindgen(js_class = PairFold)]
impl JsPairFold {
    #[wasm_bindgen(constructor)]
    pub fn new(
        #[wasm_bindgen(unchecked_param_type = "number | bigint")] reach: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number | bigint")] budget: JsValue,
    ) -> Out<JsPairFold> {
        core::PairFold::new(count(&reach)?, count(&budget)?)
            .map(JsPairFold)
            .map_err(refused)
    }

    /// Takes an array of tokens, in order, whole or not at all.
    pub fn push(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "readonly string[]")] tokens: JsValue,
    ) -> Out<()> {
        self.0
            .push(&strings(&tokens, "the tokens")?)
            .map_err(refused)
    }

    /// Marks a cut: a place no pair crosses.
    pub fn cut(&mut self) -> Out<()> {
        self.0.cut().map_err(refused)
    }

    /// Merges the fold of what follows, a fold of the same reach, into this one.
    pub fn merge(&mut self, other: &JsPairFold) -> Out<()> {
        self.0.merge(&other.0).map_err(refused)
    }

    /// The reach.
    pub fn reach(&self) -> u32 {
        self.0.reach()
    }

    /// The budget of entries.
    pub fn budget(&self) -> u32 {
        self.0.budget()
    }

    /// The tokens taken.
    #[wasm_bindgen(unchecked_return_type = "number | bigint")]
    pub fn tokens(&self) -> JsValue {
        super::tally(self.0.tokens())
    }

    /// The cuts marked.
    #[wasm_bindgen(unchecked_return_type = "number | bigint")]
    pub fn cuts(&self) -> JsValue {
        super::tally(self.0.cuts())
    }

    /// The entries held: distinct tokens and distinct pairs.
    pub fn entries(&self) -> u32 {
        self.0.entries()
    }

    /// How many times a token was taken; 0 when it never was.
    #[wasm_bindgen(unchecked_return_type = "number | bigint")]
    pub fn count(&self, token: &str) -> JsValue {
        super::tally(self.0.count(token))
    }

    /// How many times `second` followed `first` within the reach; 0 when it never did.
    #[wasm_bindgen(unchecked_return_type = "number | bigint")]
    pub fn pair(&self, first: &str, second: &str) -> JsValue {
        super::tally(self.0.pair(first, second))
    }

    /// The first tokens of the first stretch, at most `reach` of them.
    pub fn head(&self) -> Vec<String> {
        self.0.head()
    }

    /// The last tokens of the last stretch, at most `reach` of them.
    pub fn tail(&self) -> Vec<String> {
        self.0.tail()
    }

    /// Every token with its count, ascending by the token's bytes.
    #[wasm_bindgen(unchecked_return_type = "readonly (readonly [string, number | bigint])[]")]
    pub fn ones(&self) -> JsValue {
        counted(&self.0.ones())
    }

    /// Every pair with its count, ascending by the bytes of the first token, then the second.
    #[wasm_bindgen(
        unchecked_return_type = "readonly (readonly [string, string, number | bigint])[]"
    )]
    pub fn pairs(&self) -> JsValue {
        frozen(self.0.pairs().iter().map(|(first, second, n)| {
            frozen([
                JsValue::from_str(first),
                JsValue::from_str(second),
                super::tally(*n),
            ])
        }))
    }

    /// The fold's one byte form. The budget is not written.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in lower-case hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// The fold these bytes write, held under a budget. Refused with `OutsideDomain` where they
    /// are not a fold's bytes, and with `BudgetSpent` where it holds more entries than `budget`.
    pub fn read(
        data: &[u8],
        #[wasm_bindgen(unchecked_param_type = "number | bigint")] budget: JsValue,
    ) -> Out<JsPairFold> {
        core::PairFold::read(data, count(&budget)?)
            .map(JsPairFold)
            .map_err(refused)
    }
}

/// Whether a `PairFold` is the fold of these marks at this reach (TALLY-PAIRS): `marks` is an
/// array of strings, with `null` for a cut. Counted again from the marks.
#[wasm_bindgen]
pub fn tally_check_pairs(
    #[wasm_bindgen(js_name = marks, unchecked_param_type = "readonly (string | null)[]")]
    given: JsValue,
    #[wasm_bindgen(unchecked_param_type = "number | bigint")] reach: JsValue,
    fold: &JsPairFold,
) -> Out<bool> {
    Ok(core::check_pairs(&marks(&given)?, count(&reach)?, &fold.0))
}

/// The frequent tokens under a fixed number of counters (TALLY-HEAVY), each count with its bound:
/// the summary of Misra and Gries, merged as Agarwal and others merge it. `new HeavyFold(counters)`
/// is the empty fold, with 1 to 1,048,576 counters. `push(tokens)` takes an array of strings, each
/// of at most 65,535 bytes of UTF-8, whole or not at all; `merge(other)` adds another fold of the
/// same number of counters, and is commutative but not associative. For every token of the input
/// `floor(token)` is never above its true count and `ceiling(token)`, which is `floor` and
/// `slack()` together, never below it. `bytes()` is the fold's one byte form, `digest()` its
/// SHA-256, and `HeavyFold.read(bytes)` reads it back: a check of form, not of truth, which is
/// `checkHeavy`'s. A count is a number while it is a safe integer and a `BigInt` past it. `free()`
/// the fold when done.
#[wasm_bindgen(js_name = HeavyFold)]
pub struct JsHeavyFold(core::HeavyFold);

#[wasm_bindgen(js_class = HeavyFold)]
impl JsHeavyFold {
    #[wasm_bindgen(constructor)]
    pub fn new(
        #[wasm_bindgen(unchecked_param_type = "number | bigint")] counters: JsValue,
    ) -> Out<JsHeavyFold> {
        core::HeavyFold::new(count(&counters)?)
            .map(JsHeavyFold)
            .map_err(refused)
    }

    /// Takes an array of tokens, one after another, whole or not at all.
    pub fn push(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "readonly string[]")] tokens: JsValue,
    ) -> Out<()> {
        self.0
            .push(&strings(&tokens, "the tokens")?)
            .map_err(refused)
    }

    /// Merges another fold of the same number of counters into this one.
    pub fn merge(&mut self, other: &JsHeavyFold) -> Out<()> {
        self.0.merge(&other.0).map_err(refused)
    }

    /// The number of counters.
    pub fn counters(&self) -> u32 {
        self.0.counters()
    }

    /// The tokens taken, over every fold merged in.
    #[wasm_bindgen(unchecked_return_type = "number | bigint")]
    pub fn seen(&self) -> JsValue {
        super::tally(self.0.seen())
    }

    /// The sum of the counters.
    #[wasm_bindgen(unchecked_return_type = "number | bigint")]
    pub fn kept(&self) -> JsValue {
        super::tally(self.0.kept())
    }

    /// How far below its true count a count may be: `(seen − kept) div (counters + 1)`.
    #[wasm_bindgen(unchecked_return_type = "number | bigint")]
    pub fn slack(&self) -> JsValue {
        super::tally(self.0.slack())
    }

    /// A token's counter, 0 when it holds none: never above its true count.
    #[wasm_bindgen(unchecked_return_type = "number | bigint")]
    pub fn floor(&self, token: &str) -> JsValue {
        super::tally(self.0.floor(token))
    }

    /// `floor(token) + slack()`: never below the token's true count.
    #[wasm_bindgen(unchecked_return_type = "number | bigint")]
    pub fn ceiling(&self, token: &str) -> JsValue {
        super::tally(self.0.ceiling(token))
    }

    /// The tokens holding a counter, each with it: the greatest count first, then by bytes.
    #[wasm_bindgen(unchecked_return_type = "readonly (readonly [string, number | bigint])[]")]
    pub fn items(&self) -> JsValue {
        counted(&self.0.items())
    }

    /// The fold's one byte form.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in lower-case hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// The fold these bytes write. Refused with `OutsideDomain` where they are not a fold's
    /// bytes.
    pub fn read(data: &[u8]) -> Out<JsHeavyFold> {
        core::HeavyFold::read(data)
            .map(JsHeavyFold)
            .map_err(refused)
    }
}

/// Whether a `HeavyFold` holds its bound on these tokens (TALLY-HEAVY): counted again from the
/// tokens. A fold made by pushes and one made by merging parts are accepted alike.
#[wasm_bindgen]
pub fn tally_check_heavy(
    #[wasm_bindgen(unchecked_param_type = "readonly string[]")] tokens: JsValue,
    fold: &JsHeavyFold,
) -> Out<bool> {
    Ok(core::check_heavy(&strings(&tokens, "the tokens")?, &fold.0))
}

/// Two exact numbers, as a frozen array of their texts.
fn ends((lower, upper): (Rational, Rational)) -> JsValue {
    frozen([exact_out(&lower), exact_out(&upper)])
}

/// The association ratio of two words from their counts (TALLY-ASSOCIATION; Church & Hanks
/// 1990): `new Association(pair, first, second, tokens, reach)` holds how often the second word
/// followed the first within the reach, how often each occurs, how many tokens were counted, and
/// the reach, a window of w words being a reach of w − 1. The ratio, `pair·tokens /
/// (first·second)`, is exact, as its text; `information()` is two exact texts, multiples of 2^-48
/// at most 2^-44 apart, with log₂ of the ratio between them, and `adjusted()` two at most
/// 20·2^-48 apart with log₂ of the ratio over the reach. `exceeds(bits)` and `order` are decided
/// exactly, with no logarithm.
/// `OutsideDomain` where the reach is outside 1 to 1024, a word never occurs, a word is counted
/// more often than there are tokens, or the pair more often than the reach allows. A count is a
/// number while it is a safe integer and a `BigInt` past it. Two values are compared by
/// `digest()`. `free()` it when done.
#[wasm_bindgen(js_name = tally_Association)]
pub struct JsAssociation(core::Association);

#[wasm_bindgen(js_class = tally_Association)]
impl JsAssociation {
    #[wasm_bindgen(constructor)]
    pub fn new(
        #[wasm_bindgen(unchecked_param_type = "number | bigint")] pair: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number | bigint")] first: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number | bigint")] second: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number | bigint")] tokens: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number | bigint")] reach: JsValue,
    ) -> Out<JsAssociation> {
        let (pair, first, second, tokens) = (
            count(&pair)?,
            count(&first)?,
            count(&second)?,
            count(&tokens)?,
        );
        core::Association::new(pair, first, second, tokens, count(&reach)?)
            .map(JsAssociation)
            .map_err(refused)
    }

    /// The association of two tokens as a `PairFold` counted them, at its reach.
    pub fn of(fold: &JsPairFold, first: &str, second: &str) -> Out<JsAssociation> {
        core::Association::of(&fold.0, first, second)
            .map(JsAssociation)
            .map_err(refused)
    }

    /// How often the second word followed the first within the reach.
    #[wasm_bindgen(unchecked_return_type = "number | bigint")]
    pub fn pair(&self) -> JsValue {
        super::tally(self.0.pair())
    }

    /// How often the first word occurs.
    #[wasm_bindgen(unchecked_return_type = "number | bigint")]
    pub fn first(&self) -> JsValue {
        super::tally(self.0.first())
    }

    /// How often the second word occurs.
    #[wasm_bindgen(unchecked_return_type = "number | bigint")]
    pub fn second(&self) -> JsValue {
        super::tally(self.0.second())
    }

    /// How many tokens were counted.
    #[wasm_bindgen(unchecked_return_type = "number | bigint")]
    pub fn tokens(&self) -> JsValue {
        super::tally(self.0.tokens())
    }

    /// The reach, from 1 to 1024.
    pub fn reach(&self) -> u32 {
        self.0.reach()
    }

    /// The ratio `pair·tokens / (first·second)` in lowest terms, as exact text: `p` or `p/q`.
    #[wasm_bindgen(unchecked_return_type = "string")]
    pub fn ratio(&self) -> Out<JsValue> {
        Ok(exact_out(&self.0.ratio().map_err(refused)?))
    }

    /// Whether the ratio is above `2 ** bits`, exactly.
    pub fn exceeds(
        &self,
        #[wasm_bindgen(unchecked_param_type = "number | bigint")] bits: JsValue,
    ) -> Out<bool> {
        let bits = i32::try_from(signed(&bits)?).map_err(|_| overflow("the association"))?;
        Ok(self.0.exceeds(bits))
    }

    /// Two exact texts with log₂ of the ratio between them.
    #[wasm_bindgen(unchecked_return_type = "readonly [string, string]")]
    pub fn information(&self) -> Out<JsValue> {
        Ok(ends(self.0.information().map_err(refused)?))
    }

    /// Two exact texts with log₂ of the ratio over the reach between them.
    #[wasm_bindgen(unchecked_return_type = "readonly [string, string]")]
    pub fn adjusted(&self) -> Out<JsValue> {
        Ok(ends(self.0.adjusted().map_err(refused)?))
    }

    /// Dunning's log-likelihood ratio of the same counts, at reach 1 only.
    pub fn likelihood(&self) -> Out<JsLogLikelihood> {
        self.0.likelihood().map(JsLogLikelihood).map_err(refused)
    }

    /// The association's one byte form.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in lower-case hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// The association these bytes write. Refused with `OutsideDomain` where they are not an
    /// association's bytes or hold counts `Association` refuses.
    pub fn read(data: &[u8]) -> Out<JsAssociation> {
        core::Association::read(data)
            .map(JsAssociation)
            .map_err(refused)
    }
}

/// -1, 0 or 1 as the ratio over the reach of `left` is below, equal to or above that of `right`,
/// exactly (TALLY-ASSOCIATION).
#[wasm_bindgen]
pub fn tally_order(left: &JsAssociation, right: &JsAssociation) -> i8 {
    match core::order(&left.0, &right.0) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    }
}

/// Whether an `Association` holds the counts of these marks for these two words at its reach
/// (TALLY-ASSOCIATION): `marks` is an array of strings, with `null` for a cut. Counted again from
/// the marks.
#[wasm_bindgen]
pub fn tally_check_association(
    #[wasm_bindgen(js_name = marks, unchecked_param_type = "readonly (string | null)[]")]
    given: JsValue,
    first: &str,
    second: &str,
    association: &JsAssociation,
) -> Out<bool> {
    Ok(core::check_association(
        &marks(&given)?,
        first,
        second,
        &association.0,
    ))
}

/// Whether `lower` and `upper`, two exact values, whole multiples of 2^-48 with `lower <= upper`,
/// hold log₂ of the ratio between them, or of the ratio over the reach where `adjusted`
/// (TALLY-ASSOCIATION). The pair must be at least 1. Decided again from the counts: `true` is a
/// proof, `false` means not confirmed.
#[wasm_bindgen]
pub fn tally_check_enclosure(
    association: &JsAssociation,
    adjusted: bool,
    #[wasm_bindgen(unchecked_param_type = "number | bigint | string")] lower: JsValue,
    #[wasm_bindgen(unchecked_param_type = "number | bigint | string")] upper: JsValue,
) -> Out<bool> {
    Ok(core::check_enclosure(
        &association.0,
        adjusted,
        &exact(&lower)?,
        &exact(&upper)?,
    ))
}
