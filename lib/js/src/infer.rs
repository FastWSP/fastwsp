//! The binding of `fastwsp::know::infer`.

use super::{count, frozen, outside, refused, show, Out};
use fastwsp::know::infer;
use js_sys::Array;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

/// The most occurrences `HornRules` takes, one a rule and one a body atom: `2^24`.
const HORN_OCCURRENCES: usize = 1 << 24;

/// The rules as given, pairs `[body, head]`, read one by one into the core's form. The
/// occurrences, one a rule and one a body atom, are counted as they are read, and the reading
/// stops at the first one past `2^24`: what was read is by then more than `HornRules` takes, so
/// the core refuses it in its own words and the rest of the array is never held. A rule is read
/// in place, so a rule that is no pair costs nothing before it is refused. No other test is made
/// here.
fn horn_rules_of(v: &JsValue) -> Out<Vec<(Vec<u32>, u32)>> {
    if !Array::is_array(v) {
        return Err(outside("rules", format!("{} is not an array", show(v))));
    }
    let rules: &Array = v.unchecked_ref();
    let mut seen = 0usize;
    let mut out = Vec::new();
    for i in 0..rules.length() {
        let rule = rules.get(i);
        if !Array::is_array(&rule) {
            return Err(outside(
                "a rule",
                format!("{} is not an array", show(&rule)),
            ));
        }
        let rule: &Array = rule.unchecked_ref();
        if rule.length() != 2 {
            return Err(outside(
                "a rule",
                format!("{} items, not a body and a head", rule.length()),
            ));
        }
        let head: u32 = count(&rule.get(1))?;
        let body = rule.get(0);
        if !Array::is_array(&body) {
            return Err(outside(
                "a body",
                format!("{} is not an array", show(&body)),
            ));
        }
        let body: &Array = body.unchecked_ref();
        seen += 1;
        let mut atoms = Vec::new();
        for j in 0..body.length() {
            if seen > HORN_OCCURRENCES {
                break;
            }
            atoms.push(count(&body.get(j))?);
            seen += 1;
        }
        out.push((atoms, head));
        if seen > HORN_OCCURRENCES {
            break;
        }
    }
    Ok(out)
}

/// Whole numbers as a frozen array of numbers.
fn numbers_out(v: &[u32]) -> JsValue {
    frozen(v.iter().map(|a| JsValue::from_f64(f64::from(*a))))
}

/// If-then rules over the atoms `0..atoms` (INFER-HORN), in one canonical form: `rules` is an
/// array of pairs `[body, head]`, "if every atom of the body follows, the head follows", and a
/// fact is a rule with an empty body. Each body is kept sorted without repeats and the rules
/// sorted by head, then body, without repeats; a rule's index is its place in that order.
/// Refused with `OutsideDomain`: more than `2^22` atoms; more than `2^24` occurrences, counted
/// as given, one a rule and one a body atom; a head or a body atom that is not below `atoms`.
#[wasm_bindgen(js_name = HornRules)]
pub struct JsHornRules(pub(crate) infer::HornRules);

#[wasm_bindgen(js_class = HornRules)]
impl JsHornRules {
    #[wasm_bindgen(constructor)]
    pub fn new(
        atoms: JsValue,
        #[wasm_bindgen(unchecked_param_type = "readonly (readonly [readonly number[], number])[]")]
        rules: JsValue,
    ) -> Out<JsHornRules> {
        infer::HornRules::new(count(&atoms)?, &horn_rules_of(&rules)?)
            .map(JsHornRules)
            .map_err(refused)
    }

    /// The number of atoms the rules speak of.
    pub fn atoms(&self) -> u32 {
        self.0.atoms()
    }

    /// The number of rules, in the canonical form.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether there is no rule.
    #[wasm_bindgen(js_name = isEmpty)]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The rule at `index` in the canonical order, as `[body, head]` with the body ascending;
    /// absent past the end. The index is read in 64 bits, as on the other surfaces: one that this
    /// module's word cannot hold is past the end all the same.
    #[wasm_bindgen(unchecked_return_type = "readonly [readonly number[], number] | undefined")]
    pub fn rule(&self, index: JsValue) -> Out<JsValue> {
        let index: u64 = count(&index)?;
        let rule = usize::try_from(index).ok().and_then(|i| self.0.rule(i));
        Ok(match rule {
            Some((body, head)) => frozen([numbers_out(body), JsValue::from_f64(f64::from(head))]),
            None => JsValue::UNDEFINED,
        })
    }

    /// Its canonical bytes.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// The rules whose bytes these are. Refused with `OutsideDomain`: bytes `bytes()` would not
    /// write, rules out of their canonical form among them.
    pub fn read(data: &[u8]) -> Out<JsHornRules> {
        infer::HornRules::read(data)
            .map(JsHornRules)
            .map_err(refused)
    }
}

/// What follows from a set of rules (INFER-HORN), and its own certificate: for every atom its
/// stage, the least round in which it follows (0 where it does not), and its reason, the least
/// rule that gives it there. Made by `hornClosure` or read from bytes; a closure read from
/// bytes is a claim about some rules until `hornCheck` accepts it.
#[wasm_bindgen(js_name = HornClosure)]
pub struct JsHornClosure(pub(crate) infer::HornClosure);

#[wasm_bindgen(js_class = HornClosure)]
impl JsHornClosure {
    /// The number of atoms the closure speaks of.
    pub fn atoms(&self) -> u32 {
        self.0.atoms()
    }

    /// How many atoms follow.
    pub fn count(&self) -> u32 {
        self.0.count()
    }

    /// Whether `atom` follows. Refused with `OutsideDomain` for an atom not below `atoms()`.
    pub fn follows(&self, atom: JsValue) -> Out<bool> {
        self.0.follows(count(&atom)?).map_err(refused)
    }

    /// The least round in which `atom` follows, from 1; 0 where it does not follow. Refused
    /// with `OutsideDomain` for an atom not below `atoms()`.
    pub fn stage(&self, atom: JsValue) -> Out<u32> {
        self.0.stage(count(&atom)?).map_err(refused)
    }

    /// The index of the rule that gives `atom` in its stage; absent where it does not follow.
    /// Refused with `OutsideDomain` for an atom not below `atoms()`.
    pub fn reason(&self, atom: JsValue) -> Out<Option<u32>> {
        self.0.reason(count(&atom)?).map_err(refused)
    }

    /// The atoms that follow, ascending.
    #[wasm_bindgen(unchecked_return_type = "readonly number[]")]
    pub fn derived(&self) -> JsValue {
        numbers_out(&self.0.derived())
    }

    /// The rules that derive `atom` from the facts, by index, each after the rules that give
    /// its body, the last one the reason of `atom`; empty where `atom` does not follow. Refused
    /// with `OutsideDomain`: an atom not below `atoms()`, rules over another number of atoms,
    /// or a closure that is not a derivation by these rules.
    #[wasm_bindgen(unchecked_return_type = "readonly number[]")]
    pub fn derivation(&self, rules: &JsHornRules, atom: JsValue) -> Out<JsValue> {
        self.0
            .derivation(&rules.0, count(&atom)?)
            .map(|steps| numbers_out(&steps))
            .map_err(refused)
    }

    /// Its canonical bytes.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// The closure whose bytes these are. Refused with `OutsideDomain`: bytes `bytes()` would
    /// not write.
    pub fn read(data: &[u8]) -> Out<JsHornClosure> {
        infer::HornClosure::read(data)
            .map(JsHornClosure)
            .map_err(refused)
    }
}

/// What follows from `rules` (INFER-HORN): the least set of atoms closed under the rules, each
/// atom with its stage and its reason. It cannot be refused: the sizes were refused when the
/// rules were made.
#[wasm_bindgen]
pub fn infer_horn_closure(rules: &JsHornRules) -> JsHornClosure {
    JsHornClosure(infer::horn_closure(&rules.0))
}

/// Accepts `closure` exactly when it is what follows from `rules`, reading the rules and the
/// closure alone; otherwise refused with `OutsideDomain`, naming the first test that fails with
/// its atom or rule.
#[wasm_bindgen]
pub fn infer_horn_check(rules: &JsHornRules, closure: &JsHornClosure) -> Out<()> {
    infer::horn_check(&rules.0, &closure.0).map_err(refused)
}
