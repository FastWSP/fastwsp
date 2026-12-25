//! The binding of the int16 codes of `fastwsp::ground::vec`: vectors as int16 codes, each with
//! one dyadic scale.

use super::{count, exact_out, frozen, list, outside, overflow, refused, s, show, signed, Out};
use fastwsp::ground::vec;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

const INT16: &str = "int16 vectors";

/// Floats given as a `Float64Array` or a `Float32Array` (each value widened exactly), or as an
/// array of numbers.
fn int16_floats(v: &JsValue) -> Out<Vec<f64>> {
    if let Some(t) = v.dyn_ref::<js_sys::Float64Array>() {
        return Ok(t.to_vec());
    }
    if let Some(t) = v.dyn_ref::<js_sys::Float32Array>() {
        return Ok(t.to_vec().into_iter().map(f64::from).collect());
    }
    list(v, INT16)?
        .iter()
        .map(|x| {
            x.as_f64()
                .ok_or_else(|| outside(INT16, format!("{} is not a number", show(x))))
        })
        .collect()
}

/// Vectors of one dimension as int16 codes, each with one dyadic scale (VEC-INT16): the scale of
/// a vector is `m·2^e`, `m` a 24-bit whole number, the least with `32767·m·2^e` at least the
/// vector's largest magnitude, and each value is coded as itself over the scale, rounded to
/// nearest, ties to even. `Int16Vectors.fromF64(dim, values)` reads floats exactly, as a
/// `Float64Array`, a `Float32Array` or an array of numbers; `Int16Vectors.fromI64(dim, values)`
/// reads whole numbers exactly, as a `BigInt64Array` or an array of safe integers or `BigInt`s.
/// `codes()` copies the codes out as an `Int16Array`. `bytes()`, `digest()` and
/// `Int16Vectors.read(data)` write it, name it and read it back.
#[wasm_bindgen(js_name = Int16Vectors)]
pub struct JsInt16Vectors(pub(crate) vec::Int16Vectors);

/// The class of a value of int16 vectors, for a binding that returns one.
pub(crate) fn int16_vectors_out(v: vec::Int16Vectors) -> JsInt16Vectors {
    JsInt16Vectors(v)
}

#[wasm_bindgen(js_class = Int16Vectors)]
impl JsInt16Vectors {
    /// The vectors `values` holds, `dim` floats each, row-major, each read exactly. Refused with
    /// `OutsideDomain`: `dim` 0, a number of values that is not a multiple of `dim`, and a value
    /// that is not finite.
    #[wasm_bindgen(js_name = fromF64)]
    pub fn from_f64(dim: JsValue, values: JsValue) -> Out<JsInt16Vectors> {
        vec::Int16Vectors::from_f64(count(&dim)?, &int16_floats(&values)?)
            .map(int16_vectors_out)
            .map_err(refused)
    }

    /// The vectors `values` holds, `dim` whole numbers each, row-major, read exactly. Refused
    /// with `OutsideDomain` as `fromF64` is, and with `Overflow` for a number outside a 64-bit
    /// integer.
    #[wasm_bindgen(js_name = fromI64)]
    pub fn from_i64(dim: JsValue, values: JsValue) -> Out<JsInt16Vectors> {
        let typed = values
            .dyn_ref::<js_sys::BigInt64Array>()
            .map(js_sys::BigInt64Array::to_vec);
        let values: Vec<i64> = match typed {
            Some(copied) => copied,
            None => list(&values, INT16)?
                .iter()
                .map(|x| i64::try_from(signed(x)?).map_err(|_| overflow(INT16)))
                .collect::<Out<_>>()?,
        };
        vec::Int16Vectors::from_i64(count(&dim)?, &values)
            .map(int16_vectors_out)
            .map_err(refused)
    }

    /// The vectors `rows` holds sparsely, one array a vector of `[index, value]` pairs, the
    /// indices increasing and below `dim` and every value not listed 0, as `hashedCounts` gives
    /// them. They are the vectors `fromI64` gives for the same values written out. Refused with
    /// `OutsideDomain`: `dim` 0, a pair that is not two numbers, an index that is negative, at or
    /// past `dim`, or not past the one before it in its row; and with `Overflow` for a value
    /// outside a 64-bit integer or codes past what memory can hold.
    #[wasm_bindgen(js_name = fromSparse)]
    pub fn from_sparse(dim: JsValue, rows: JsValue) -> Out<JsInt16Vectors> {
        let dim: usize = count(&dim)?;
        let rows = list(&rows, INT16)?
            .iter()
            .enumerate()
            .map(|(r, row)| {
                list(row, INT16)?
                    .iter()
                    .map(|pair| {
                        let items = list(pair, INT16)?;
                        let [i, v] = &items[..] else {
                            return Err(outside(
                                INT16,
                                format!("row {r}: {} is not an [index, value] pair", show(pair)),
                            ));
                        };
                        let i = signed(i)?;
                        let index = u64::try_from(i).map_err(|_| {
                            let reason = if i < 0 {
                                format!("row {r}: index {i} is no index: an index is a whole number from 0")
                            } else {
                                format!("row {r}: index {i} is not below the dimension {dim}")
                            };
                            outside(INT16, reason)
                        })?;
                        let value = i64::try_from(signed(v)?).map_err(|_| overflow(INT16))?;
                        Ok((index, value))
                    })
                    .collect::<Out<Vec<_>>>()
            })
            .collect::<Out<Vec<_>>>()?;
        vec::Int16Vectors::from_sparse(dim, &rows)
            .map(int16_vectors_out)
            .map_err(refused)
    }

    /// The dimension of every vector.
    #[wasm_bindgen(getter)]
    pub fn dim(&self) -> usize {
        self.0.dim()
    }

    /// The number of vectors.
    #[wasm_bindgen(getter)]
    pub fn length(&self) -> usize {
        self.0.len()
    }

    /// Every code, `length · dim` of them, row-major, copied out as an `Int16Array`.
    pub fn codes(&self) -> js_sys::Int16Array {
        js_sys::Int16Array::from(self.0.codes())
    }

    /// The codes of vector `i`, an `Int16Array`. Refused with `OutsideDomain` when there is no
    /// vector `i`.
    pub fn row(&self, i: JsValue) -> Out<js_sys::Int16Array> {
        self.0
            .row(count(&i)?)
            .map(js_sys::Int16Array::from)
            .map_err(refused)
    }

    /// The scale of vector `i` as `[m, e]`, for `m·2^e`; `[0, 0]` for a vector of zeros.
    pub fn scale(&self, i: JsValue) -> Out<JsValue> {
        let (m, e) = self.0.scale(count(&i)?).map_err(refused)?;
        Ok(frozen([JsValue::from(m), JsValue::from(e)]))
    }

    /// The dot product of the codes of vector `i` and of `other`'s vector `j`, exact, a `BigInt`.
    /// Refused with `OutsideDomain`: dimensions that differ, and a vector that is not there.
    #[wasm_bindgen(js_name = codeDot)]
    pub fn code_dot(&self, i: JsValue, other: &JsInt16Vectors, j: JsValue) -> Out<i64> {
        self.0
            .code_dot(count(&i)?, &other.0, count(&j)?)
            .map_err(refused)
    }

    /// The cosine of the codes of vector `i` and of `other`'s vector `j` in fixed point with
    /// `fracBits` binary places, as decimal text: exactly `cosFixed` of their dot product and
    /// squared norms (the scales cancel). Refused as `codeDot` is, and for a vector of zeros.
    pub fn cosine(
        &self,
        i: JsValue,
        other: &JsInt16Vectors,
        j: JsValue,
        frac_bits: JsValue,
    ) -> Out<String> {
        self.0
            .cosine(count(&i)?, &other.0, count(&j)?, count(&frac_bits)?)
            .map(|c| c.to_string())
            .map_err(refused)
    }

    /// The cosine of vector `i`'s codes with each of `other`'s vectors, in order, each as
    /// `cosine` gives it, its decimal text, and `null` for a vector of zeros in `other`. Refused
    /// with `OutsideDomain`: dimensions that differ, no vector `i`, a vector `i` of zeros, and
    /// `fracBits` past 62.
    pub fn cosines(&self, i: JsValue, other: &JsInt16Vectors, frac_bits: JsValue) -> Out<JsValue> {
        let all = self
            .0
            .cosines(count(&i)?, &other.0, count(&frac_bits)?)
            .map_err(refused)?;
        Ok(frozen(all.iter().map(|c| match c {
            Some(c) => s(&c.to_string()),
            None => JsValue::NULL,
        })))
    }

    /// The dot product of the values the codes stand for, `s_i·s_j·(q_i · q_j)`, as exact text.
    /// Refused as `codeDot` is, and with `Overflow` when it is not a ratio of two 128-bit
    /// integers.
    pub fn similarity(&self, i: JsValue, other: &JsInt16Vectors, j: JsValue) -> Out<JsValue> {
        self.0
            .similarity(count(&i)?, &other.0, count(&j)?)
            .map(|r| exact_out(&r))
            .map_err(refused)
    }

    /// How far the similarity may lie from the dot product of the vectors that were read,
    /// `s_i·s_j·(2‖q_i‖₁ + 2‖q_j‖₁ + dim)/4`, as exact text. Refused as `similarity` is.
    pub fn bound(&self, i: JsValue, other: &JsInt16Vectors, j: JsValue) -> Out<JsValue> {
        self.0
            .bound(count(&i)?, &other.0, count(&j)?)
            .map(|r| exact_out(&r))
            .map_err(refused)
    }

    /// The bytes: a line `int16 <length> <dim>`, padded with spaces to a multiple of 8 bytes,
    /// then each scale (`m` a `u32`, `e` an `i32`, little-endian), then the codes, two bytes
    /// each, little-endian.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// The vectors whose bytes these are. Refused with `OutsideDomain`: bytes `bytes()` would not
    /// write, a vector out of its canonical form among them.
    pub fn read(data: &[u8]) -> Out<JsInt16Vectors> {
        vec::Int16Vectors::read(data)
            .map(int16_vectors_out)
            .map_err(refused)
    }
}
