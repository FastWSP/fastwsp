//! The binding of `fastwsp::ground::fact`.

use super::scan::JsScanNames;
use super::{count, exact, exact_out, frozen, list, outside, record, refused, s, show, tally, Out};
use fastwsp::ground::fact;
use js_sys::Reflect;
use wasm_bindgen::prelude::*;

#[wasm_bindgen(typescript_custom_section)]
const FACT: &str = r#"
/** A statement (FACT-STORE): `subject`, `relation` and `source`, numbers of names; `kind`,
 * `"name"` or `"whole"`; `value`, a name's number when `kind` is `"name"` and the decimal text of
 * a whole number when it is `"whole"`; `denied`, whether it says the opposite; `sureness`, an exact
 * text from 0 to 1. A frozen record. Going in, `value` and `sureness` are read exactly: a safe
 * integer, a `BigInt`, an exact text or a `Rational`. */
export type FactStatement = {
  subject: number; relation: number; kind: "name" | "whole"; value: number | string;
  denied: boolean; source: number; sureness: string;
};
/** A finding (FACT-MERGE): its kind, `"agrees"`, `"denied"` or `"two_values"`, and its two
 * witnesses, the first earlier in the store's order. A frozen record. */
export type FactFinding = {
  found: "agrees" | "denied" | "two_values"; first: FactStatement; second: FactStatement;
};
"#;

/// A field of a record, `undefined` where it has none.
fn field_of(v: &JsValue, name: &str) -> JsValue {
    Reflect::get(v, &JsValue::from_str(name)).unwrap_or(JsValue::UNDEFINED)
}

/// A kind of finding from its word.
fn found_in(v: &JsValue) -> Out<fact::Found> {
    match v.as_string().as_deref() {
        Some("agrees") => Ok(fact::Found::Agrees),
        Some("denied") => Ok(fact::Found::Denied),
        Some("two_values") => Ok(fact::Found::TwoValues),
        _ => Err(outside(
            "a kind of finding",
            format!(
                "{} is not \"agrees\", \"denied\" or \"two_values\"",
                show(v)
            ),
        )),
    }
}

/// The word of a kind of finding.
fn found_out(found: fact::Found) -> Out<JsValue> {
    match found {
        fact::Found::Agrees => Ok(s("agrees")),
        fact::Found::Denied => Ok(s("denied")),
        fact::Found::TwoValues => Ok(s("two_values")),
        _ => Err(outside(
            "a kind of finding",
            "a kind this binding does not carry".into(),
        )),
    }
}

/// A statement read from its record, through `Fact::new`, so that its refusals cross intact.
fn statement_in(v: &JsValue) -> Out<fact::Fact> {
    const OP: &str = "a statement";
    if !v.is_object() {
        return Err(outside(OP, format!("{} is not a record", show(v))));
    }
    let value = field_of(v, "value");
    let value = match field_of(v, "kind").as_string().as_deref() {
        Some("name") => fact::Value::Name(count(&value)?),
        Some("whole") => {
            let w = exact(&value)?;
            if !w.is_integer() {
                return Err(outside(
                    OP,
                    format!("{} is not a whole number", show(&value)),
                ));
            }
            fact::Value::Whole(w.numerator())
        }
        _ => {
            return Err(outside(
                OP,
                format!(
                    "the kind {} is not \"name\" or \"whole\"",
                    show(&field_of(v, "kind"))
                ),
            ))
        }
    };
    let Some(denied) = field_of(v, "denied").as_bool() else {
        return Err(outside(OP, "its denial is not a boolean".into()));
    };
    fact::Fact::new(
        count(&field_of(v, "subject"))?,
        count(&field_of(v, "relation"))?,
        value,
        denied,
        count(&field_of(v, "source"))?,
        exact(&field_of(v, "sureness"))?,
    )
    .map_err(refused)
}

/// A statement as its frozen record.
fn statement_out(f: &fact::Fact) -> Out<JsValue> {
    let (kind, value) = match f.value() {
        fact::Value::Name(n) => ("name", JsValue::from_f64(f64::from(n))),
        fact::Value::Whole(w) => ("whole", s(&w.to_string())),
        _ => {
            return Err(outside(
                "a statement",
                "a value of a kind this binding does not carry".into(),
            ))
        }
    };
    record(&[
        ("subject", JsValue::from_f64(f64::from(f.subject()))),
        ("relation", JsValue::from_f64(f64::from(f.relation()))),
        ("kind", s(kind)),
        ("value", value),
        ("denied", JsValue::from_bool(f.denied())),
        ("source", JsValue::from_f64(f64::from(f.source()))),
        ("sureness", exact_out(&f.sureness())),
    ])
}

/// Findings as a frozen array of frozen records `{found, first, second}`.
fn findings_out(list: &[fact::Finding]) -> Out<JsValue> {
    let records: Vec<JsValue> = list
        .iter()
        .map(|g| {
            record(&[
                ("found", found_out(g.found())?),
                ("first", statement_out(&g.first())?),
                ("second", statement_out(&g.second())?),
            ])
        })
        .collect::<Out<_>>()?;
    Ok(frozen(records))
}

/// Records `{found, first, second}` as findings.
fn findings_in(v: &JsValue) -> Out<Vec<fact::Finding>> {
    list(v, "the findings")?
        .iter()
        .map(|g| {
            Ok(fact::Finding::new(
                found_in(&field_of(g, "found"))?,
                statement_in(&field_of(g, "first"))?,
                statement_in(&field_of(g, "second"))?,
            ))
        })
        .collect()
}

/// A set of statements over the numbers of a table of names (FACT-STORE): `new Store(names,
/// single, limit)`, holding no statement yet, `single` the relations allowed one value a subject
/// and `limit` the most statements it may hold (at most 4,194,304). The statements are kept in
/// one order whatever order they arrive in: `insert(fact)`, `len()`, `get(index)` (`undefined`
/// for none), `contains(fact)`, `range(subject, relation?)`, and `bytes()`, `digest()` and
/// `Store.read(data, names, limit)`, which write the set, name it and read it back.
/// `count(found)` and `findings(found, skip, most)` (FACT-MERGE) give its agreements and clashes.
#[wasm_bindgen(js_name = fact_Store)]
pub struct JsFactStore(fact::Store);

#[wasm_bindgen(js_class = fact_Store)]
impl JsFactStore {
    /// The store of no statements over `names`. Refused with `OutsideDomain`: a `limit` above
    /// 4,194,304, and a relation of `single` that is not the number of a name.
    #[wasm_bindgen(constructor)]
    pub fn new(names: &JsScanNames, single: JsValue, limit: JsValue) -> Out<JsFactStore> {
        let single: Vec<u32> = list(&single, "the single relations")?
            .iter()
            .map(count)
            .collect::<Out<_>>()?;
        fact::Store::new(&names.0, &single, count(&limit)?)
            .map(JsFactStore)
            .map_err(refused)
    }

    /// Adds `fact`: `true` where it is new, `false` where it was already held. Refused with
    /// `OutsideDomain`, the store unchanged: a number that is not a name's, and a new statement
    /// in a store that already holds `limit()`.
    pub fn insert(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "FactStatement")] fact: JsValue,
    ) -> Out<bool> {
        self.0.insert(statement_in(&fact)?).map_err(refused)
    }

    /// How many statements the store holds.
    #[allow(clippy::len_without_is_empty)]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// The statement at `index` in the store's order, or `undefined` where there is none.
    #[wasm_bindgen(unchecked_return_type = "FactStatement | undefined")]
    pub fn get(&self, index: JsValue) -> Out<JsValue> {
        match self.0.get(count(&index)?) {
            Some(f) => statement_out(&f),
            None => Ok(JsValue::UNDEFINED),
        }
    }

    /// Whether the store holds `fact`, every part equal.
    pub fn contains(
        &self,
        #[wasm_bindgen(unchecked_param_type = "FactStatement")] fact: JsValue,
    ) -> Out<bool> {
        Ok(self.0.contains(&statement_in(&fact)?))
    }

    /// Where the statements of `subject` stand, or of `subject` and `relation`: `{from, to}`,
    /// the first index and one past the last; equal where there is none.
    #[wasm_bindgen(unchecked_return_type = "{ readonly from: number; readonly to: number }")]
    pub fn range(&self, subject: JsValue, relation: JsValue) -> Out<JsValue> {
        let relation = if relation.is_undefined() || relation.is_null() {
            None
        } else {
            Some(count(&relation)?)
        };
        let (from, to) = self.0.range(count(&subject)?, relation);
        record(&[
            ("from", JsValue::from_f64(from as f64)),
            ("to", JsValue::from_f64(to as f64)),
        ])
    }

    /// The relations allowed one value a subject, increasing, each once.
    pub fn single(&self) -> Vec<u32> {
        self.0.single()
    }

    /// How many names the table holds.
    #[wasm_bindgen(js_name = namesCount)]
    pub fn names_count(&self) -> u32 {
        self.0.names_count()
    }

    /// The digest of the table of names, in hex.
    #[wasm_bindgen(js_name = namesDigest)]
    pub fn names_digest(&self) -> String {
        self.0.names_digest()
    }

    /// The most statements the store may hold.
    pub fn limit(&self) -> u32 {
        self.0.limit()
    }

    /// The bytes: a line `facts <statements> <singles>`, padded with spaces to a multiple of 8
    /// bytes, the digest of the table of names and its count, the single relations, then each
    /// statement on 88 bytes, in the store's order.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// Whether `other` holds the same value: the same table, single relations and statements.
    pub fn equals(&self, other: &JsFactStore) -> bool {
        self.0 == other.0
    }

    /// The store whose bytes these are, over `names`. Refused with `OutsideDomain`: bytes
    /// `bytes()` would not write, another table of names, a `limit` above 4,194,304, and more
    /// statements than `limit`.
    pub fn read(data: &[u8], names: &JsScanNames, limit: JsValue) -> Out<JsFactStore> {
        fact::Store::read(data, &names.0, count(&limit)?)
            .map(JsFactStore)
            .map_err(refused)
    }

    /// How many findings of the kind `found` the store holds: a number, or a `BigInt` past
    /// 2⁵³ − 1.
    #[wasm_bindgen(unchecked_return_type = "number | bigint")]
    pub fn count(
        &self,
        #[wasm_bindgen(unchecked_param_type = "\"agrees\" | \"denied\" | \"two_values\"")]
        found: JsValue,
    ) -> Out<JsValue> {
        Ok(tally(self.0.count(found_in(&found)?)))
    }

    /// The findings of the kind `found` numbered from `skip`, at most `most` of them. Refused
    /// with `OutsideDomain` where `most` is above 65,536.
    #[wasm_bindgen(unchecked_return_type = "readonly FactFinding[]")]
    pub fn findings(
        &self,
        #[wasm_bindgen(unchecked_param_type = "\"agrees\" | \"denied\" | \"two_values\"")]
        found: JsValue,
        skip: JsValue,
        most: JsValue,
    ) -> Out<JsValue> {
        findings_out(
            &self
                .0
                .findings(found_in(&found)?, count(&skip)?, count(&most)?)
                .map_err(refused)?,
        )
    }
}

/// The union of two stores over one table of names (FACT-MERGE): every statement of both, each
/// part unchanged, the single relations of both and the larger limit. Refused with
/// `OutsideDomain`: two tables of names, and a union of more statements than the larger limit.
#[wasm_bindgen]
pub fn fact_merge(a: &JsFactStore, b: &JsFactStore) -> Out<JsFactStore> {
    fact::merge(&a.0, &b.0).map(JsFactStore).map_err(refused)
}

/// The bytes of a list of findings: a line `findings <count>`, padded with spaces to a multiple
/// of 8 bytes, then each finding on 184 bytes: its kind and its two statements.
#[wasm_bindgen]
pub fn fact_findings_bytes(
    #[wasm_bindgen(unchecked_param_type = "readonly FactFinding[]")] findings: JsValue,
) -> Out<Vec<u8>> {
    Ok(fact::findings_bytes(&findings_in(&findings)?))
}

/// The SHA-256 of `findingsBytes(findings)`, in hex.
#[wasm_bindgen]
pub fn fact_findings_digest(
    #[wasm_bindgen(unchecked_param_type = "readonly FactFinding[]")] findings: JsValue,
) -> Out<String> {
    Ok(fact::findings_digest(&findings_in(&findings)?))
}

/// The reasons `merged` is not exactly the union of `a` and `b`, at most the first 8; empty when
/// it is. It trusts no merge: every statement and single relation is looked for by a walk.
#[wasm_bindgen]
pub fn fact_verify_merge(a: &JsFactStore, b: &JsFactStore, merged: &JsFactStore) -> Vec<String> {
    fact::verify_merge(&a.0, &b.0, &merged.0)
}

/// The reasons `findings` is not exactly the findings of the kind `found` in `store`, in order,
/// at most the first 8; empty when it is. Refused with `BudgetSpent` where every finding given
/// is true and the recount needs more than `budget` comparisons.
#[wasm_bindgen]
pub fn fact_verify(
    store: &JsFactStore,
    #[wasm_bindgen(unchecked_param_type = "\"agrees\" | \"denied\" | \"two_values\"")]
    found: JsValue,
    #[wasm_bindgen(unchecked_param_type = "readonly FactFinding[]")] findings: JsValue,
    budget: JsValue,
) -> Out<Vec<String>> {
    fact::verify(
        &store.0,
        found_in(&found)?,
        &findings_in(&findings)?,
        count(&budget)?,
    )
    .map_err(refused)
}
