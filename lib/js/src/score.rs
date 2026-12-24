//! The binding of `fastwsp::measure::score`.

use super::{count, frozen, indices, refused, tally, Out, Rational};
use fastwsp::measure::score;
use wasm_bindgen::prelude::*;

/// What the lists of classes are called where one is not an array.
const SCORE_LISTS: &str = "the classes of the items";

/// A share as exact text, where it is defined.
fn score_share(share: Option<Rational>) -> Option<String> {
    share.map(|r| r.to_string())
}

/// The three counts of one class, or of any two sets (SCORE-CONFUSION): how many are in both,
/// how many only in the given set and how many only in the true set. `precision`, `recall` and
/// `f1` are each one division of them, as exact text, and undefined where the denominator is 0.
/// Refused with `Overflow` where the three counts do not sum within 64 bits.
#[wasm_bindgen(js_name = ClassCounts)]
pub struct JsScoreClassCounts(score::ClassCounts);

#[wasm_bindgen(js_class = ClassCounts)]
impl JsScoreClassCounts {
    #[wasm_bindgen(constructor)]
    pub fn new(
        both: JsValue,
        #[wasm_bindgen(js_name = givenOnly)] given_only: JsValue,
        #[wasm_bindgen(js_name = trueOnly)] true_only: JsValue,
    ) -> Out<JsScoreClassCounts> {
        score::ClassCounts::new(count(&both)?, count(&given_only)?, count(&true_only)?)
            .map(JsScoreClassCounts)
            .map_err(refused)
    }

    /// How many are in both the true set and the given set.
    #[wasm_bindgen(getter, unchecked_return_type = "number | bigint")]
    pub fn both(&self) -> JsValue {
        tally(self.0.both())
    }

    /// How many are in the given set and not in the true set.
    #[wasm_bindgen(getter = givenOnly, unchecked_return_type = "number | bigint")]
    pub fn given_only(&self) -> JsValue {
        tally(self.0.given_only())
    }

    /// How many are in the true set and not in the given set.
    #[wasm_bindgen(getter = trueOnly, unchecked_return_type = "number | bigint")]
    pub fn true_only(&self) -> JsValue {
        tally(self.0.true_only())
    }

    /// Precision, `both / (both + givenOnly)`, as exact text, where anything was given.
    #[wasm_bindgen(getter)]
    pub fn precision(&self) -> Option<String> {
        score_share(self.0.precision())
    }

    /// Recall, `both / (both + trueOnly)`, as exact text, where the true set is not empty.
    #[wasm_bindgen(getter)]
    pub fn recall(&self) -> Option<String> {
        score_share(self.0.recall())
    }

    /// F1, `2 both / (2 both + givenOnly + trueOnly)`, as exact text, where a count is above 0.
    #[wasm_bindgen(getter)]
    pub fn f1(&self) -> Option<String> {
        score_share(self.0.f1())
    }

    pub fn equals(&self, other: &JsScoreClassCounts) -> bool {
        self.0 == other.0
    }
}

/// One share (precision, recall or F1) over the classes of a table (SCORE-CONFUSION): its sum
/// over the classes where it is defined, how many classes that is, how many classes there are,
/// and the mean both ways, over the defined classes (undefined where there is none) and over
/// all with an undefined share counted as 0. Every fraction is exact text.
#[wasm_bindgen(js_name = ClassMean)]
pub struct JsScoreClassMean(score::ClassMean);

#[wasm_bindgen(js_class = ClassMean)]
impl JsScoreClassMean {
    /// The sum of the share over the classes where it is defined.
    #[wasm_bindgen(getter)]
    pub fn sum(&self) -> String {
        self.0.sum().to_string()
    }

    /// How many classes have the share defined.
    #[wasm_bindgen(getter)]
    pub fn defined(&self) -> f64 {
        self.0.defined() as f64
    }

    /// How many classes the table has.
    #[wasm_bindgen(getter)]
    pub fn classes(&self) -> f64 {
        self.0.classes() as f64
    }

    /// The mean over the classes where the share is defined, where there is one.
    #[wasm_bindgen(getter = overDefined)]
    pub fn over_defined(&self) -> Option<String> {
        score_share(self.0.over_defined())
    }

    /// The mean over all classes: a share that is not defined counts as 0.
    #[wasm_bindgen(getter = overAll)]
    pub fn over_all(&self) -> String {
        self.0.over_all().to_string()
    }

    pub fn equals(&self, other: &JsScoreClassMean) -> bool {
        self.0 == other.0
    }
}

/// The table of true against given classes (SCORE-CONFUSION): the cell `(truth, given)` counts
/// the items whose true class is `truth` and whose given class is `given`, classes numbered from
/// 0. `add` takes one item, `addCount` a cell's count, `addAll` two arrays of classes, `merge`
/// another table of the same classes; any cut and any order of the items gives the same table,
/// the same bytes and the same digest. Its memory is in its classes, never in its items. Refused
/// with `OutsideDomain` for no class or more than 1,024.
#[wasm_bindgen(js_name = Confusion)]
pub struct JsScoreConfusion(score::Confusion);

#[wasm_bindgen(js_class = Confusion)]
impl JsScoreConfusion {
    #[wasm_bindgen(constructor)]
    pub fn new(classes: JsValue) -> Out<JsScoreConfusion> {
        score::Confusion::new(count(&classes)?)
            .map(JsScoreConfusion)
            .map_err(refused)
    }

    /// Adds one item of true class `truth` given class `given`; a refused item adds nothing.
    pub fn add(&mut self, truth: JsValue, given: JsValue) -> Out<()> {
        self.0.add(count(&truth)?, count(&given)?).map_err(refused)
    }

    /// Adds `count` items of true class `truth` given class `given`: what `add` gives called
    /// that many times. A count of 0 changes nothing. `count` may be a `BigInt`.
    #[wasm_bindgen(js_name = addCount)]
    pub fn add_count(
        &mut self,
        truth: JsValue,
        given: JsValue,
        #[wasm_bindgen(js_name = count)] items: JsValue,
    ) -> Out<()> {
        self.0
            .add_count(count(&truth)?, count(&given)?, count(&items)?)
            .map_err(refused)
    }

    /// Adds the items of two arrays, the true class and the given class of each; a refused call
    /// adds nothing.
    #[wasm_bindgen(js_name = addAll)]
    pub fn add_all(&mut self, truth: JsValue, given: JsValue) -> Out<()> {
        self.0
            .add_all(
                &indices(&truth, SCORE_LISTS)?,
                &indices(&given, SCORE_LISTS)?,
            )
            .map_err(refused)
    }

    /// Adds every item of `other`, a table of the same classes; a refused call adds nothing.
    pub fn merge(&mut self, other: &JsScoreConfusion) -> Out<()> {
        self.0.merge(&other.0).map_err(refused)
    }

    /// The number of classes.
    #[wasm_bindgen(getter)]
    pub fn classes(&self) -> usize {
        self.0.classes()
    }

    /// The number of items: the sum of every cell.
    #[wasm_bindgen(getter, unchecked_return_type = "number | bigint")]
    pub fn items(&self) -> JsValue {
        tally(self.0.items())
    }

    /// The number of items given their true class.
    #[wasm_bindgen(getter, unchecked_return_type = "number | bigint")]
    pub fn agreed(&self) -> JsValue {
        tally(self.0.agreed())
    }

    /// Every cell, row by row: the cell `(truth, given)` is at `truth * classes + given`.
    #[wasm_bindgen(getter, unchecked_return_type = "ReadonlyArray<number | bigint>")]
    pub fn counts(&self) -> JsValue {
        frozen(self.0.counts().iter().map(|n| tally(*n)))
    }

    /// The count of one cell.
    #[wasm_bindgen(unchecked_return_type = "number | bigint")]
    pub fn count(&self, truth: JsValue, given: JsValue) -> Out<JsValue> {
        self.0
            .count(count(&truth)?, count(&given)?)
            .map(tally)
            .map_err(refused)
    }

    /// The three counts of one class: `both` its cell `(c, c)`, `trueOnly` the rest of its row
    /// and `givenOnly` the rest of its column.
    pub fn class(&self, index: JsValue) -> Out<JsScoreClassCounts> {
        self.0
            .class(count(&index)?)
            .map(JsScoreClassCounts)
            .map_err(refused)
    }

    /// The share of the items given their true class, `agreed / items`, as exact text, where
    /// there is an item.
    #[wasm_bindgen(getter)]
    pub fn pooled(&self) -> Option<String> {
        score_share(self.0.pooled())
    }

    /// Precision over the classes, the shares summed in the order of the classes, each step over
    /// the least common multiple of the two denominators before it is reduced. Refused with
    /// `Overflow` where that multiple or the numerator over it passes 127 bits, or either mean
    /// does not fit an exact fraction: a step can fail where its reduced value, or the whole sum,
    /// would fit, so renaming the classes can turn a mean into a refusal or a refusal into a
    /// mean, and never gives another value.
    #[wasm_bindgen(js_name = meanPrecision)]
    pub fn mean_precision(&self) -> Out<JsScoreClassMean> {
        self.0
            .mean_precision()
            .map(JsScoreClassMean)
            .map_err(refused)
    }

    /// Recall over the classes. Refused as `meanPrecision` is.
    #[wasm_bindgen(js_name = meanRecall)]
    pub fn mean_recall(&self) -> Out<JsScoreClassMean> {
        self.0.mean_recall().map(JsScoreClassMean).map_err(refused)
    }

    /// F1 over the classes: the mean of the per-class F1, not the F1 of the mean precision and
    /// the mean recall. Refused as `meanPrecision` is.
    #[wasm_bindgen(js_name = meanF1)]
    pub fn mean_f1(&self) -> Out<JsScoreClassMean> {
        self.0.mean_f1().map(JsScoreClassMean).map_err(refused)
    }

    /// The table as ledger fields: `record`, `classes`, `items`, and one `cell` for each count
    /// above 0, row by row. Equal tables have equal bytes.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// A table read back from `bytes()`. Refused with `OutsideDomain`, naming what does not read.
    pub fn read(data: &[u8]) -> Out<JsScoreConfusion> {
        score::Confusion::read(data)
            .map(JsScoreConfusion)
            .map_err(refused)
    }

    pub fn equals(&self, other: &JsScoreConfusion) -> bool {
        self.0 == other.0
    }
}

/// The table of two arrays, the true class and the given class of each item, over `classes`
/// classes (SCORE-CONFUSION). Refused with `OutsideDomain` for no class or more than 1,024, for
/// arrays of different lengths and for a class that is not below `classes`.
#[wasm_bindgen]
pub fn score_confusion(truth: JsValue, given: JsValue, classes: JsValue) -> Out<JsScoreConfusion> {
    score::confusion(
        &indices(&truth, SCORE_LISTS)?,
        &indices(&given, SCORE_LISTS)?,
        count(&classes)?,
    )
    .map(JsScoreConfusion)
    .map_err(refused)
}

/// Whether `claim` is the table of the two arrays, decided without building one: every item is
/// taken out of a copy of the claim's cells. A table of more classes with the same cells holds
/// too. Refused with `OutsideDomain` for arrays of different lengths.
#[wasm_bindgen]
pub fn score_check_confusion(
    truth: JsValue,
    given: JsValue,
    claim: &JsScoreConfusion,
) -> Out<bool> {
    score::check_confusion(
        &indices(&truth, SCORE_LISTS)?,
        &indices(&given, SCORE_LISTS)?,
        &claim.0,
    )
    .map_err(refused)
}
