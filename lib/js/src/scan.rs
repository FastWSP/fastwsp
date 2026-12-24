//! The binding of `fastwsp::ground::scan`.

use super::{count, frozen, list, outside, record, refused, show, tally, Out};
use fastwsp::ground::scan;
use js_sys::{Reflect, Uint8Array};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(typescript_custom_section)]
const HIT: &str = r#"
/** One occurrence of a name in a text (SCAN-AHO-CORASICK): `start`, the offset of its first byte,
 * and `end`, the offset one past its last byte, both counted in bytes from the start of the whole
 * text, each a number, or a `BigInt` past 2⁵³ − 1; and `pattern`, the name's number in the table.
 * A frozen record. Going in, an offset is a safe integer or a `BigInt`. */
export type ScanHit = { start: number | bigint; end: number | bigint; pattern: number };
"#;

/// Hits as a frozen array of frozen records `{start, end, pattern}`.
fn hits_out(hits: &[scan::Hit]) -> Out<JsValue> {
    let records: Vec<JsValue> = hits
        .iter()
        .map(|h| {
            record(&[
                ("start", tally(h.start())),
                ("end", tally(h.end())),
                ("pattern", JsValue::from_f64(f64::from(h.pattern()))),
            ])
        })
        .collect::<Out<_>>()?;
    Ok(frozen(records))
}

/// Records `{start, end, pattern}` as hits.
fn hits_in(v: &JsValue) -> Out<Vec<scan::Hit>> {
    let field = |hit: &JsValue, name: &str| {
        Reflect::get(hit, &JsValue::from_str(name)).unwrap_or(JsValue::UNDEFINED)
    };
    list(v, "the hits")?
        .iter()
        .map(|hit| {
            Ok(scan::Hit::new(
                count(&field(hit, "start"))?,
                count(&field(hit, "end"))?,
                count(&field(hit, "pattern"))?,
            ))
        })
        .collect()
}

/// A static table of names (SCAN-TRIE): `new Names(names, limit)` from an array of
/// `Uint8Array`, each of at least one byte and no two equal, holding at most `limit` nodes (at
/// most 2^24). The names are numbered from 0 in increasing byte order, whatever order they were
/// given in. `len()`, `nodes()`, `number(name)` and `name(number)` (`undefined` for none),
/// `longestPrefix(text)`, and `bytes()`, `digest()` and `Names.read(data, limit)`.
#[wasm_bindgen(js_name = scan_Names)]
pub struct JsScanNames(pub(crate) scan::Names);

#[wasm_bindgen(js_class = scan_Names)]
impl JsScanNames {
    /// The table of `names`. Refused with `OutsideDomain`: a name of no bytes, a name given
    /// twice, a `limit` above 2^24, and names that need more than `limit` nodes.
    #[wasm_bindgen(constructor)]
    pub fn new(names: JsValue, limit: JsValue) -> Out<JsScanNames> {
        let names: Vec<Vec<u8>> = list(&names, "the names")?
            .iter()
            .map(|name| {
                name.dyn_ref::<Uint8Array>()
                    .map(Uint8Array::to_vec)
                    .ok_or_else(|| outside("a name", format!("{} is not a Uint8Array", show(name))))
            })
            .collect::<Out<_>>()?;
        scan::Names::new(&names, count(&limit)?)
            .map(JsScanNames)
            .map_err(refused)
    }

    /// How many names the table holds.
    #[allow(clippy::len_without_is_empty)]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// How many nodes the table holds: 1, and 1 for every distinct prefix of a name.
    pub fn nodes(&self) -> usize {
        self.0.nodes()
    }

    /// The number of `name`, or `undefined` where it is not a name of the table.
    pub fn number(&self, name: &[u8]) -> Option<u32> {
        self.0.number(name)
    }

    /// The name numbered `number`, or `undefined` where the table holds no such number.
    pub fn name(&self, number: JsValue) -> Out<Option<Vec<u8>>> {
        Ok(self.0.name(count(&number)?))
    }

    /// The number of the longest name that begins `text`, or `undefined` where no name does.
    #[wasm_bindgen(js_name = longestPrefix)]
    pub fn longest_prefix(&self, text: &[u8]) -> Option<u32> {
        self.0.longest_prefix(text)
    }

    /// The bytes: a line `names <count> <tail>`, padded with spaces to a multiple of 8 bytes;
    /// for each name two `u64`, how many leading bytes it shares with the name before and how
    /// many more it has; then those remaining bytes, in order.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// The table whose bytes these are. Refused with `OutsideDomain`: bytes `bytes()` would not
    /// write, a `limit` above 2^24, and more nodes than `limit`.
    pub fn read(data: &[u8], limit: JsValue) -> Out<JsScanNames> {
        scan::Names::read(data, count(&limit)?)
            .map(JsScanNames)
            .map_err(refused)
    }
}

/// A scan in progress (SCAN-AHO-CORASICK): which matcher it belongs to, how many symbols were
/// read and where the matcher stands. `Matcher.start()` makes one and `Matcher.push` advances
/// it; `position()` is how many symbols were read.
#[wasm_bindgen(js_name = ScanState)]
pub struct JsScanState(scan::ScanState);

#[wasm_bindgen(js_class = ScanState)]
impl JsScanState {
    /// How many symbols were read so far: a number, or a `BigInt` past 2⁵³ − 1.
    #[wasm_bindgen(unchecked_return_type = "number | bigint")]
    pub fn position(&self) -> JsValue {
        tally(self.0.position())
    }
}

/// Every occurrence of every name of a table in a text of bytes (SCAN-AHO-CORASICK):
/// `new Matcher(names, boundary)`, the boundary a `Uint8Array` of byte values, empty for none.
/// An occurrence stands when the byte before it and the byte after it are outside the class, or
/// the text ends there. A hit is a frozen record `{start, end, pattern}`: byte offsets and the
/// name's number, in increasing order of end, then of start. `find(text, budget)` gives the hits
/// of a whole text; `start()`, `push(state, chunk, budget)` and `close(state)` read a text in
/// chunks; `stateBytes`, `stateDigest` and `readState` hand a scan over.
#[wasm_bindgen(js_name = scan_Matcher)]
pub struct JsScanMatcher(scan::Matcher);

#[wasm_bindgen(js_class = scan_Matcher)]
impl JsScanMatcher {
    /// The matcher of `names` under the class `boundary`, whose bytes may come in any order and
    /// more than once.
    #[wasm_bindgen(constructor)]
    pub fn new(names: &JsScanNames, boundary: &[u8]) -> JsScanMatcher {
        JsScanMatcher(scan::Matcher::new(names.0.clone(), boundary))
    }

    /// The table of names.
    pub fn names(&self) -> JsScanNames {
        JsScanNames(self.0.names().clone())
    }

    /// The class of the boundary rule: its bytes in increasing order, each once.
    pub fn boundary(&self) -> Vec<u8> {
        self.0.boundary()
    }

    /// The most hits one symbol can settle. A budget of at least this always reads a byte.
    #[wasm_bindgen(js_name = mostAtOnce)]
    pub fn most_at_once(&self) -> u32 {
        self.0.most_at_once()
    }

    /// The bytes: the line `matcher`, the class as 32 bytes of bits, then the table's bytes.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// The state before any byte is read.
    pub fn start(&self) -> JsScanState {
        JsScanState(self.0.start())
    }

    /// Reads `chunk` as the next bytes of the text and advances `state`: `{hits, read}`, the
    /// hits it settles and how many bytes of the chunk were read. It stops before a byte whose
    /// hits would make the list longer than `budget`; push the rest of the chunk again. Refused,
    /// the state unchanged: `OutsideDomain` for a state of another matcher, `Overflow` where the
    /// position would pass 2^64 − 1, `BudgetSpent` where the first byte settles more than
    /// `budget`.
    #[wasm_bindgen(
        unchecked_return_type = "{ readonly hits: readonly ScanHit[]; readonly read: number }"
    )]
    pub fn push(&self, state: &mut JsScanState, chunk: &[u8], budget: JsValue) -> Out<JsValue> {
        let mut next = state.0.clone();
        let (hits, read) = self
            .0
            .push(&mut next, chunk, count(&budget)?)
            .map_err(refused)?;
        let answer = record(&[
            ("hits", hits_out(&hits)?),
            ("read", JsValue::from_f64(read as f64)),
        ])?;
        state.0 = next;
        Ok(answer)
    }

    /// The hits that stand if the text ends where the state is. The state is not changed.
    /// Refused with `OutsideDomain` for a state of another matcher.
    #[wasm_bindgen(unchecked_return_type = "readonly ScanHit[]")]
    pub fn close(&self, state: &JsScanState) -> Out<JsValue> {
        hits_out(&self.0.close(&state.0).map_err(refused)?)
    }

    /// Every hit of the whole `text`, in order. Refused with `BudgetSpent` where the text holds
    /// more hits than `budget`.
    #[wasm_bindgen(unchecked_return_type = "readonly ScanHit[]")]
    pub fn find(&self, text: &[u8], budget: JsValue) -> Out<JsValue> {
        hits_out(&self.0.find(text, count(&budget)?).map_err(refused)?)
    }

    /// The bytes of a state: the line `scan`, the matcher's digest, the position, then the end
    /// of the text read that begins a name and the last symbols' membership of the class.
    /// Refused with `OutsideDomain` for a state of another matcher.
    #[wasm_bindgen(js_name = stateBytes)]
    pub fn state_bytes(&self, state: &JsScanState) -> Out<Vec<u8>> {
        self.0.state_bytes(&state.0).map_err(refused)
    }

    /// The SHA-256 of `stateBytes(state)`, in hex. Refused as it is.
    #[wasm_bindgen(js_name = stateDigest)]
    pub fn state_digest(&self, state: &JsScanState) -> Out<String> {
        self.0.state_digest(&state.0).map_err(refused)
    }

    /// The state whose bytes these are. Refused with `OutsideDomain`: another head, another
    /// matcher's digest, another window, a wrong length, a suffix that begins no name, or window
    /// bytes that cannot stand with it. Whether a scan could have reached the state is not asked.
    #[wasm_bindgen(js_name = readState)]
    pub fn read_state(&self, data: &[u8]) -> Out<JsScanState> {
        self.0.read_state(data).map(JsScanState).map_err(refused)
    }
}

/// The bytes of a list of hits: a line `hits <count>`, padded with spaces to a multiple of 8
/// bytes, then each hit's start, end and name's number, each a `u64`, little-endian.
#[wasm_bindgen]
pub fn scan_hits_bytes(
    #[wasm_bindgen(unchecked_param_type = "readonly ScanHit[]")] hits: JsValue,
) -> Out<Vec<u8>> {
    Ok(scan::hits_bytes(&hits_in(&hits)?))
}

/// The SHA-256 of `hitsBytes(hits)`, in hex.
#[wasm_bindgen]
pub fn scan_hits_digest(
    #[wasm_bindgen(unchecked_param_type = "readonly ScanHit[]")] hits: JsValue,
) -> Out<String> {
    Ok(scan::hits_digest(&hits_in(&hits)?))
}

/// The reasons `hits` is not exactly the standing occurrences of the names in `text` under the
/// class `boundary`, at most the first 8; empty when it is. It trusts no matcher: each hit is
/// held against the text and the names, and the hits are counted against a plain search.
#[wasm_bindgen]
pub fn scan_verify(
    names: &JsScanNames,
    boundary: &[u8],
    text: &[u8],
    #[wasm_bindgen(unchecked_param_type = "readonly ScanHit[]")] hits: JsValue,
) -> Out<Vec<String>> {
    Ok(scan::verify(&names.0, boundary, text, &hits_in(&hits)?))
}
