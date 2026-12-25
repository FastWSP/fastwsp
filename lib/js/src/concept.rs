//! The binding of `fastwsp::make::concept`.

use super::{count, frozen, given, list, n, outside, refused, Out};
use fastwsp::ground::bits::Bits;
use fastwsp::make::concept;
use wasm_bindgen::prelude::*;

/// The capacity a set given for `attributes` attributes is read at: one past the most a table
/// may have where `attributes` passes it, so that a count the crate refuses sets no large set
/// aside before it is refused.
fn concept_capacity(attributes: usize) -> usize {
    attributes.min(concept::MAX_ATTRIBUTES + 1)
}

/// A set given as an array of whole numbers, below `capacity`, as `Bits::from_members` reads it.
fn concept_set(capacity: usize, v: &JsValue, what: &'static str) -> Out<Bits> {
    let members = list(v, what)?
        .iter()
        .map(count)
        .collect::<Out<Vec<usize>>>()?;
    Bits::from_members(capacity, &members).map_err(refused)
}

/// Sets given as an array of arrays.
fn concept_sets(capacity: usize, v: &JsValue, what: &'static str) -> Out<Vec<Bits>> {
    list(v, what)?
        .iter()
        .map(|s| concept_set(capacity, s, what))
        .collect()
}

/// An absent set (`undefined` or `null`), or a set.
fn concept_maybe(capacity: usize, v: &JsValue, what: &'static str) -> Out<Option<Bits>> {
    given(v).map(|s| concept_set(capacity, s, what)).transpose()
}

/// A set as a frozen array of its members, increasing.
fn concept_out(b: &Bits) -> JsValue {
    frozen(b.members().map(n))
}

/// An absent set as `undefined`.
fn concept_maybe_out(b: Option<&Bits>) -> JsValue {
    b.map_or(JsValue::UNDEFINED, concept_out)
}

/// A table of objects and attributes (CONCEPT-CLOSURE): `rows` holds, for each object in turn,
/// the attributes it has, each a whole number below `attributes`. Refused with `OutsideDomain`
/// past 1,024 attributes, 65,536 rows or 4,194,304 cells, or for a member not below `attributes`.
#[wasm_bindgen(js_name = concept_Context)]
pub struct JsConceptContext(pub(crate) concept::Context);

impl JsConceptContext {
    /// The class of a table of the crate.
    pub(crate) fn of(context: concept::Context) -> Self {
        Self(context)
    }
}

#[wasm_bindgen(js_class = concept_Context)]
impl JsConceptContext {
    #[wasm_bindgen(constructor)]
    pub fn new(
        attributes: JsValue,
        #[wasm_bindgen(unchecked_param_type = "readonly (readonly number[])[]")] rows: JsValue,
    ) -> Out<JsConceptContext> {
        let attributes: usize = count(&attributes)?;
        let rows = concept_sets(concept_capacity(attributes), &rows, "the rows")?;
        concept::Context::new(attributes, rows)
            .map(JsConceptContext::of)
            .map_err(refused)
    }

    /// The number of objects.
    #[wasm_bindgen(getter)]
    pub fn objects(&self) -> usize {
        self.0.objects()
    }

    /// The number of attributes.
    #[wasm_bindgen(getter)]
    pub fn attributes(&self) -> usize {
        self.0.attributes()
    }

    /// The attributes `object` has; `undefined` past the last object.
    #[wasm_bindgen(unchecked_return_type = "readonly number[] | undefined")]
    pub fn row(&self, object: JsValue) -> Out<JsValue> {
        let object: usize = count(&object)?;
        Ok(concept_maybe_out(self.0.row(object)))
    }

    /// The group of `attributes`: every object whose row holds them all.
    #[wasm_bindgen(unchecked_return_type = "readonly number[]")]
    pub fn extent(
        &self,
        #[wasm_bindgen(unchecked_param_type = "readonly number[]")] attributes: JsValue,
    ) -> Out<JsValue> {
        let b = concept_set(self.0.attributes(), &attributes, "a set of attributes")?;
        self.0.extent(&b).map(|e| concept_out(&e)).map_err(refused)
    }

    /// What `objects` share: every attribute in all their rows; every attribute when `objects`
    /// is empty.
    #[wasm_bindgen(unchecked_return_type = "readonly number[]")]
    pub fn intent(
        &self,
        #[wasm_bindgen(unchecked_param_type = "readonly number[]")] objects: JsValue,
    ) -> Out<JsValue> {
        let a = concept_set(self.0.objects(), &objects, "a set of objects")?;
        self.0.intent(&a).map(|i| concept_out(&i)).map_err(refused)
    }

    /// The closure of `attributes`: what its group shares.
    #[wasm_bindgen(unchecked_return_type = "readonly number[]")]
    pub fn closure(
        &self,
        #[wasm_bindgen(unchecked_param_type = "readonly number[]")] attributes: JsValue,
    ) -> Out<JsValue> {
        let b = concept_set(self.0.attributes(), &attributes, "a set of attributes")?;
        self.0.closure(&b).map(|c| concept_out(&c)).map_err(refused)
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
}

/// Closed sets that follow one another in the order (CONCEPT-CLOSURE): `after`, the set it
/// starts after (`undefined` or `null`: from the first closed set), and the sets listed. Built
/// as a value to be checked by `verifyListing`; refused with `OutsideDomain` past 1,024
/// attributes or 65,536 sets, for a member not below `attributes`, or for sets not strictly
/// rising in the order after `after`.
#[wasm_bindgen(js_name = concept_Listing)]
pub struct JsConceptListing(pub(crate) concept::Listing);

impl JsConceptListing {
    /// The class of a listing of the crate.
    pub(crate) fn of(listing: concept::Listing) -> Self {
        Self(listing)
    }
}

#[wasm_bindgen(js_class = concept_Listing)]
impl JsConceptListing {
    #[wasm_bindgen(constructor)]
    pub fn new(
        attributes: JsValue,
        #[wasm_bindgen(unchecked_param_type = "readonly number[] | null | undefined")]
        after: JsValue,
        #[wasm_bindgen(unchecked_param_type = "readonly (readonly number[])[]")] intents: JsValue,
    ) -> Out<JsConceptListing> {
        let attributes: usize = count(&attributes)?;
        let width = concept_capacity(attributes);
        let after = concept_maybe(width, &after, "the set after")?;
        let intents = concept_sets(width, &intents, "the listed sets")?;
        concept::Listing::new(attributes, after, intents)
            .map(JsConceptListing::of)
            .map_err(refused)
    }

    /// The number of attributes of its table.
    #[wasm_bindgen(getter)]
    pub fn attributes(&self) -> usize {
        self.0.attributes()
    }

    /// The set it starts after; `undefined`: from the first closed set.
    #[wasm_bindgen(getter, unchecked_return_type = "readonly number[] | undefined")]
    pub fn after(&self) -> JsValue {
        concept_maybe_out(self.0.after())
    }

    /// The sets listed, in the order.
    #[wasm_bindgen(getter, unchecked_return_type = "readonly (readonly number[])[]")]
    pub fn intents(&self) -> JsValue {
        frozen(self.0.intents().iter().map(concept_out))
    }

    /// The number of sets listed.
    #[wasm_bindgen(getter)]
    pub fn length(&self) -> usize {
        self.0.len()
    }

    /// The set to go on from: the last listed, else the set it starts after; `undefined` for
    /// neither.
    #[wasm_bindgen(getter, unchecked_return_type = "readonly number[] | undefined")]
    pub fn last(&self) -> JsValue {
        concept_maybe_out(self.0.last())
    }

    /// True when the last set is the whole attribute set: no closed set follows.
    #[wasm_bindgen(getter)]
    pub fn ended(&self) -> bool {
        self.0.ended()
    }

    /// True when it starts at the first closed set and has ended: every closed set of a table.
    #[wasm_bindgen(getter)]
    pub fn whole(&self) -> bool {
        self.0.whole()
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
}

/// Rules over a table's attributes (CONCEPT-IMPLICATIONS): `rules` holds pairs
/// `[premise, conclusion]`, the premises strictly rising in the order. Built as a value to be
/// checked by `verifyBasis`; refused with `OutsideDomain` past 1,024 attributes or 65,536 rules,
/// for a member not below `attributes`, an empty conclusion or one that shares a member with its
/// premise, or premises not strictly rising.
#[wasm_bindgen(js_name = concept_Basis)]
pub struct JsConceptBasis(pub(crate) concept::Basis);

impl JsConceptBasis {
    /// The class of a base of the crate.
    pub(crate) fn of(basis: concept::Basis) -> Self {
        Self(basis)
    }
}

#[wasm_bindgen(js_class = concept_Basis)]
impl JsConceptBasis {
    #[wasm_bindgen(constructor)]
    pub fn new(
        attributes: JsValue,
        #[wasm_bindgen(
            unchecked_param_type = "readonly (readonly [readonly number[], readonly number[]])[]"
        )]
        rules: JsValue,
    ) -> Out<JsConceptBasis> {
        let attributes: usize = count(&attributes)?;
        let width = concept_capacity(attributes);
        let rules = list(&rules, "the rules")?
            .iter()
            .map(|pair| {
                let items = list(pair, "a rule")?;
                let [p, q] = items.as_slice() else {
                    return Err(outside(
                        "a rule",
                        "it is not two sets [premise, conclusion]".into(),
                    ));
                };
                Ok((
                    concept_set(width, p, "a premise")?,
                    concept_set(width, q, "a conclusion")?,
                ))
            })
            .collect::<Out<Vec<(Bits, Bits)>>>()?;
        concept::Basis::new(attributes, rules)
            .map(JsConceptBasis::of)
            .map_err(refused)
    }

    /// The number of attributes of its table.
    #[wasm_bindgen(getter)]
    pub fn attributes(&self) -> usize {
        self.0.attributes()
    }

    /// The rules, in the order of their premises, each `[premise, conclusion]`.
    #[wasm_bindgen(
        getter,
        unchecked_return_type = "readonly (readonly [readonly number[], readonly number[]])[]"
    )]
    pub fn rules(&self) -> JsValue {
        frozen(
            self.0
                .rules()
                .iter()
                .map(|(p, q)| frozen([concept_out(p), concept_out(q)])),
        )
    }

    /// The number of rules.
    #[wasm_bindgen(getter)]
    pub fn length(&self) -> usize {
        self.0.len()
    }

    /// The least set that holds `attributes` and keeps every rule.
    #[wasm_bindgen(unchecked_return_type = "readonly number[]")]
    pub fn closure(
        &self,
        #[wasm_bindgen(unchecked_param_type = "readonly number[]")] attributes: JsValue,
    ) -> Out<JsValue> {
        let b = concept_set(self.0.attributes(), &attributes, "a set of attributes")?;
        self.0.closure(&b).map(|c| concept_out(&c)).map_err(refused)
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
}

/// The closed set that follows `after` in the order (CONCEPT-CLOSURE); the first closed set
/// when `after` is `undefined` or `null`; `undefined` when none follows. `after` need not be
/// closed.
#[wasm_bindgen(unchecked_return_type = "readonly number[] | undefined")]
pub fn concept_next_intent(
    context: &JsConceptContext,
    #[wasm_bindgen(unchecked_param_type = "readonly number[] | null | undefined")] after: JsValue,
) -> Out<JsValue> {
    let after = concept_maybe(context.0.attributes(), &after, "the set after")?;
    concept::next_intent(&context.0, after.as_ref())
        .map(|b| concept_maybe_out(b.as_ref()))
        .map_err(refused)
}

/// The first `limit` closed sets after `after` (from the first closed set when `undefined` or
/// `null`), in the order (CONCEPT-CLOSURE); fewer only where they end. Refused with
/// `OutsideDomain` for `limit` past 65,536.
#[wasm_bindgen]
pub fn concept_concepts(
    context: &JsConceptContext,
    #[wasm_bindgen(unchecked_param_type = "readonly number[] | null | undefined")] after: JsValue,
    limit: JsValue,
) -> Out<JsConceptListing> {
    let after = concept_maybe(context.0.attributes(), &after, "the set after")?;
    let limit: usize = count(&limit)?;
    concept::concepts(&context.0, after.as_ref(), limit)
        .map(JsConceptListing::of)
        .map_err(refused)
}

/// The reasons `listing` is not closed sets of `context` that follow one another in the order,
/// read from the table alone; empty when it is.
#[wasm_bindgen]
pub fn concept_verify_listing(
    context: &JsConceptContext,
    listing: &JsConceptListing,
) -> Out<Vec<String>> {
    concept::verify_listing(&context.0, &listing.0).map_err(refused)
}

/// The canonical base of the rules that hold in `context` (CONCEPT-IMPLICATIONS): one rule for
/// each pseudo-closed set, each giving what its closure adds. Refused with `OutsideDomain` past
/// 65,536 rules and with `BudgetSpent` where the closed and pseudo-closed sets outnumber
/// `budget`; `budget` past 2^32 - 1 is refused as `Overflow`.
#[wasm_bindgen]
pub fn concept_implications(context: &JsConceptContext, budget: JsValue) -> Out<JsConceptBasis> {
    let budget: u32 = count(&budget)?;
    concept::implications(&context.0, budget)
        .map(JsConceptBasis::of)
        .map_err(refused)
}

/// The reasons `basis` is not the canonical base of `context`, proved from the table and
/// `listing`, which must be every closed set of the table; empty when it is.
#[wasm_bindgen]
pub fn concept_verify_basis(
    context: &JsConceptContext,
    listing: &JsConceptListing,
    basis: &JsConceptBasis,
) -> Out<Vec<String>> {
    concept::verify_basis(&context.0, &listing.0, &basis.0).map_err(refused)
}
