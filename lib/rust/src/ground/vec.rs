//! `vec`: vectors as int8 or int16 codes, each vector with one dyadic scale, and the space a vector was made in.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - VEC-INT8 int8 codes of vectors, with an exact similarity and a certified bound: [`Int8Vectors`], [`SCALE_MIN`], implemented
//! - VEC-INT16 int16 codes of vectors, with an exact similarity and a certified bound: [`Int16Vectors`], implemented
//! - VEC-SPACE a space as a value: vectors of different spaces refuse to meet, and no shared slot is told from a scored zero: [`Space`], [`Family`], [`Coding`], [`Meeting`], [`meet`], [`verify_meeting`], implemented
//!
//! **Vectors arrive as data.** fastwsp computes no vector of its own and calls no model: a
//! caller hands in numbers (an encoder's output, counts from the hashing trick), and they are
//! read exactly, a finite `f64` as the dyadic number it is and an `i64` as itself.
//!
//! **One scale a vector, the least that holds its peak.** A vector's scale is `s = m·2^e`, with
//! `m` a 24-bit whole number (`2^23 ≤ m < 2^24`), the least such number with `127·s ≥ peak`, the
//! largest magnitude in the vector. A value `x` is coded as `x / s` rounded to the nearest whole
//! number, ties to even, so every code lies in `[−127, 127]` and one of them is `±127`. A vector of
//! zeros has the codes 0 and the scale `m = 0`, `e = 0`. This is the absmax scheme of Dettmers et
//! al. (2022), with the scale a dyadic number rather than a float, so the codes are exact and the
//! same on every platform.
//!
//! **What the codes keep.** Every value is within `s/2` of its code's value `q·s`. So for two
//! vectors `x`, `y` of dimension `d`, read with scales `s_x`, `s_y` and codes `q_x`, `q_y`, the
//! dot product of the codes' values, `s_x·s_y·(q_x · q_y)`, is within
//! `s_x·s_y·(2‖q_x‖₁ + 2‖q_y‖₁ + d)/4` of `x · y`: each product `x_i·y_i` differs from its codes'
//! by at most `|q_xi|·s_x·s_y/2 + |q_yi|·s_x·s_y/2 + s_x·s_y/4`. [`Int8Vectors::similarity`] and
//! [`Int8Vectors::bound`] give both exactly. And the cosine of two code vectors is a cosine of
//! whole numbers, in which the scales cancel: [`Int8Vectors::cosine`] gives it exactly, in fixed
//! point, by [`crate::ground::num::cos_fixed`].

use crate::error::amount;
use crate::ground::num::{cos_fixed, Rational, COS_FRAC_BITS};
use crate::ground::text::{hex, Sha256};
use crate::Error;

const OP: &str = "int8 vectors";
const OP_READ: &str = "int8 vectors read from bytes";
const OP_SIMILARITY: &str = "the similarity of int8 vectors";

/// The least scale mantissa: a non-zero vector's `m` is at least this, and below twice it.
pub const SCALE_MIN: u32 = 1 << 23;

fn refuse(operation: &'static str, reason: impl Into<String>) -> Error {
    Error::OutsideDomain {
        operation,
        reason: reason.into(),
    }
}

/// A number read exactly: `±a·2^k`, `a ≤ 2^63`.
#[derive(Clone, Copy)]
struct Dyadic {
    negative: bool,
    a: u128,
    k: i32,
}

impl Dyadic {
    /// A finite `f64` as the dyadic number it is.
    fn of_finite(x: f64) -> Self {
        let bits = x.to_bits();
        let field = ((bits >> 52) & 0x7ff) as i32;
        let fraction = u128::from(bits & ((1 << 52) - 1));
        let (a, k) = if field == 0 {
            (fraction, -1074)
        } else {
            (fraction | (1 << 52), field - 1075)
        };
        Self {
            negative: x.is_sign_negative(),
            a,
            k,
        }
    }

    fn of_i64(x: i64) -> Self {
        Self {
            negative: x < 0,
            a: u128::from(x.unsigned_abs()),
            k: 0,
        }
    }

    /// `(A, K)` with `a·2^k = A·2^K` and `2^63 ≤ A < 2^64`; `None` for zero.
    fn normal(self) -> Option<(u128, i32)> {
        if self.a == 0 {
            return None;
        }
        let shift = self.a.leading_zeros() - 64;
        Some((self.a << shift, self.k - shift as i32))
    }
}

/// `n / d` rounded to the nearest whole number, ties to even.
fn round_half_even(n: u128, d: u128) -> u128 {
    let (q, r) = (n / d, n % d);
    match r.cmp(&(d - r)) {
        std::cmp::Ordering::Greater => q + 1,
        std::cmp::Ordering::Equal => q + (q & 1),
        std::cmp::Ordering::Less => q,
    }
}

/// The scale `(m, e)` of a vector whose largest magnitude is `peak`: the least `m·2^e` with
/// `2^23 ≤ m < 2^24` and `top·m·2^e ≥ peak`, for the largest code `top` (127 or 32767).
fn scale_of(peak: (u128, i32), top: u32) -> (u32, i32) {
    let (a, k) = peak;
    let top = u128::from(top);
    // With b the bit length of top, a/top lies in (2^(63 − b), 2^(65 − b)), so floor(log2(a/top))
    // is 63 − b or 64 − b: 56 or 57 for 127, 48 or 49 for 32767.
    let b = 128 - top.leading_zeros() as i32;
    let n: i32 = if a >= top << (64 - b) { 64 - b } else { 63 - b };
    let d: u128 = top << (n - 23);
    let m = a.div_ceil(d);
    let e = n + k - 23;
    if m == 1 << 24 {
        (SCALE_MIN, e + 1)
    } else {
        (m as u32, e)
    }
}

/// The code of `x` at the scale `(m, e)`, `m > 0`, where `|x| ≤ top·m·2^e`: `x/(m·2^e)` rounded
/// to the nearest whole number, ties to even, never past `top` in magnitude.
fn code_of(x: Dyadic, m: u32, e: i32, top: u32) -> i32 {
    if x.a == 0 {
        return 0;
    }
    let m = u128::from(m);
    let t = i64::from(x.k) - i64::from(e);
    let q = if t >= 0 {
        // |x| ≤ top·m·2^e, so a·2^t ≤ top·m < 2^39 and t ≤ 39.
        round_half_even(x.a << t.min(64) as u32, m)
    } else if t <= -42 {
        // a ≤ 2^63 and m ≥ 2^23, so a / (m·2^−t) ≤ 2^−2: below a half.
        0
    } else {
        round_half_even(x.a, m << (-t) as u32)
    };
    let q = q.min(u128::from(top)) as i32;
    if x.negative {
        -q
    } else {
        q
    }
}

/// Vectors of one dimension as int8 codes, each with one dyadic scale (VEC-INT8). Always in
/// its canonical form (see the module): equal vectors give equal codes, scales and bytes.
///
/// # Example
///
/// ```
/// use fastwsp::ground::vec::Int8Vectors;
///
/// // Two vectors of dimension 2: (3, 4) and (6, 8), which point the same way.
/// let v = Int8Vectors::from_i64(2, &[3, 4, 6, 8])?;
/// assert_eq!((v.len(), v.dim()), (2, 2));
/// assert_eq!(v.cosine(0, &v, 1, 8)?, 256);
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Int8Vectors {
    dim: usize,
    codes: Vec<i8>,
    scales: Vec<(u32, i32)>,
}

impl Int8Vectors {
    fn from_dyadics(dim: usize, len: usize, values: impl Fn(usize) -> Dyadic) -> Self {
        let rows = len / dim;
        let mut codes = Vec::with_capacity(len);
        let mut scales = Vec::with_capacity(rows);
        for r in 0..rows {
            let row = (r * dim..(r + 1) * dim).map(&values);
            let peak = row
                .clone()
                .filter_map(Dyadic::normal)
                .max_by(|x, y| x.1.cmp(&y.1).then(x.0.cmp(&y.0)));
            match peak {
                None => {
                    codes.extend(std::iter::repeat_n(0, dim));
                    scales.push((0, 0));
                }
                Some(peak) => {
                    let (m, e) = scale_of(peak, 127);
                    codes.extend(row.map(|x| code_of(x, m, e, 127) as i8));
                    scales.push((m, e));
                }
            }
        }
        Self { dim, codes, scales }
    }

    fn shape(dim: usize, len: usize) -> Result<(), Error> {
        if dim == 0 {
            return Err(refuse(OP, "a vector has at least one dimension"));
        }
        if !len.is_multiple_of(dim) {
            return Err(refuse(
                OP,
                format!("{len} values are not whole vectors of dimension {dim}"),
            ));
        }
        Ok(())
    }

    /// The vectors `values` holds, `dim` values each, row-major, each value read exactly.
    /// Refused with `OutsideDomain`: `dim = 0`, a number of values that is not a multiple of
    /// `dim`, and a value that is not finite.
    pub fn from_f64(dim: usize, values: &[f64]) -> Result<Self, Error> {
        Self::shape(dim, values.len())?;
        if let Some(i) = values.iter().position(|x| !x.is_finite()) {
            return Err(refuse(
                OP,
                format!("value {i} is {}, not finite", values[i]),
            ));
        }
        // Each value is read where it lies, twice (for the peak, then for the code), so nothing
        // beside the codes is held.
        Ok(Self::from_dyadics(dim, values.len(), |i| {
            Dyadic::of_finite(values[i])
        }))
    }

    /// The vectors `values` holds, `dim` whole numbers each, row-major: counts, as the hashing
    /// trick and a vocabulary give them, read exactly at any size. Refused with `OutsideDomain`:
    /// `dim = 0`, and a number of values that is not a multiple of `dim`.
    pub fn from_i64(dim: usize, values: &[i64]) -> Result<Self, Error> {
        Self::shape(dim, values.len())?;
        Ok(Self::from_dyadics(dim, values.len(), |i| {
            Dyadic::of_i64(values[i])
        }))
    }

    /// The vectors `rows` holds sparsely, one list a vector of `(index, value)` pairs, the
    /// indices increasing and below `dim` and every value not listed 0: the hashing trick's
    /// counts as [`crate::ground::lex::hashed_counts`] gives them, read as they come. They are the
    /// vectors [`Int8Vectors::from_i64`] gives for the same values written out in full, with the
    /// same codes, scales and bytes, and nothing is held beside the codes but the pairs. Refused
    /// with `OutsideDomain`: `dim = 0`, an index at or past `dim`, and an index not past the one
    /// before it in its row; and with `Overflow` where the codes are more than memory can hold.
    pub fn from_sparse(dim: usize, rows: &[Vec<(u64, i64)>]) -> Result<Self, Error> {
        if dim == 0 {
            return Err(refuse(OP, "a vector has at least one dimension"));
        }
        for (r, row) in rows.iter().enumerate() {
            let mut last: Option<u64> = None;
            for &(i, _) in row {
                if usize::try_from(i).map_or(true, |i| i >= dim) {
                    return Err(refuse(
                        OP,
                        format!("row {r}: index {i} is not below the dimension {dim}"),
                    ));
                }
                if let Some(l) = last.filter(|&l| i <= l) {
                    return Err(refuse(
                        OP,
                        format!("row {r}: index {i} does not come after {l}"),
                    ));
                }
                last = Some(i);
            }
        }
        let overflow = || Error::Overflow { operation: OP };
        let len = rows.len().checked_mul(dim).ok_or_else(overflow)?;
        let mut codes: Vec<i8> = Vec::new();
        codes.try_reserve_exact(len).map_err(|_| overflow())?;
        let mut scales = Vec::new();
        scales
            .try_reserve_exact(rows.len())
            .map_err(|_| overflow())?;
        for row in rows {
            let start = codes.len();
            codes.resize(start + dim, 0);
            let peak = row
                .iter()
                .filter_map(|&(_, v)| Dyadic::of_i64(v).normal())
                .max_by(|x, y| x.1.cmp(&y.1).then(x.0.cmp(&y.0)));
            let Some(peak) = peak else {
                scales.push((0, 0));
                continue;
            };
            let (m, e) = scale_of(peak, 127);
            for &(i, v) in row {
                // Checked above: every index is below dim, so it is a usize.
                codes[start + i as usize] = code_of(Dyadic::of_i64(v), m, e, 127) as i8;
            }
            scales.push((m, e));
        }
        Ok(Self { dim, codes, scales })
    }

    /// The number of vectors.
    pub fn len(&self) -> usize {
        self.scales.len()
    }

    /// Whether there is no vector.
    pub fn is_empty(&self) -> bool {
        self.scales.is_empty()
    }

    /// The dimension of every vector.
    pub fn dim(&self) -> usize {
        self.dim
    }

    /// Every code, `len() · dim()` of them, row-major, in place.
    pub fn codes(&self) -> &[i8] {
        &self.codes
    }

    fn at(&self, i: usize) -> Result<usize, Error> {
        if i < self.len() {
            Ok(i)
        } else {
            Err(refuse(
                OP,
                format!("there is no vector {i}: there are {}", self.len()),
            ))
        }
    }

    /// The codes of vector `i`. Refused with `OutsideDomain` when there is no vector `i`.
    pub fn row(&self, i: usize) -> Result<&[i8], Error> {
        let i = self.at(i)?;
        Ok(&self.codes[i * self.dim..(i + 1) * self.dim])
    }

    /// The scale of vector `i`, `(m, e)` for `m·2^e`; `(0, 0)` for a vector of zeros. Refused
    /// with `OutsideDomain` when there is no vector `i`.
    pub fn scale(&self, i: usize) -> Result<(u32, i32), Error> {
        Ok(self.scales[self.at(i)?])
    }

    fn pair<'a>(
        &'a self,
        i: usize,
        other: &'a Self,
        j: usize,
    ) -> Result<(&'a [i8], &'a [i8]), Error> {
        if self.dim != other.dim {
            return Err(refuse(
                OP,
                format!(
                    "a vector of dimension {} and one of dimension {}",
                    self.dim, other.dim
                ),
            ));
        }
        Ok((self.row(i)?, other.row(j)?))
    }

    /// The dot product of the codes of vector `i` and of `other`'s vector `j`, exact. Refused
    /// with `OutsideDomain`: dimensions that differ, and a vector that is not there.
    pub fn code_dot(&self, i: usize, other: &Self, j: usize) -> Result<i64, Error> {
        let (a, b) = self.pair(i, other, j)?;
        Ok(a.iter()
            .zip(b)
            .map(|(&x, &y)| i64::from(x) * i64::from(y))
            .sum())
    }

    /// The cosine of the codes of vector `i` and of `other`'s vector `j`, in fixed point with
    /// `frac_bits` binary places: exactly [`cos_fixed`] of their dot product and squared norms,
    /// in which the scales cancel. Refused with `OutsideDomain` as `code_dot` is, and as
    /// `cos_fixed` is: a vector of zeros, and `frac_bits` past its limit.
    pub fn cosine(&self, i: usize, other: &Self, j: usize, frac_bits: u32) -> Result<i128, Error> {
        let dot = self.code_dot(i, other, j)?;
        let (a, b) = self.pair(i, other, j)?;
        let norm2 = |v: &[i8]| -> i128 { v.iter().map(|&x| i128::from(x) * i128::from(x)).sum() };
        cos_fixed(i128::from(dot), norm2(a), norm2(b), frac_bits)
    }

    /// The cosine of vector `i`'s codes with each of `other`'s vectors, in order: each one
    /// [`Int8Vectors::cosine`] gives, and `None` for a vector of zeros in `other`, which has no
    /// direction. One call ranks a set by its cosine to one vector, where calling `cosine` would
    /// take one call a vector. Refused with `OutsideDomain`: dimensions that differ, no vector
    /// `i`, a vector `i` of zeros, and `frac_bits` past [`COS_FRAC_BITS`]; with `Overflow` where
    /// the cosines are more than memory can hold.
    pub fn cosines(
        &self,
        i: usize,
        other: &Self,
        frac_bits: u32,
    ) -> Result<Vec<Option<i128>>, Error> {
        let norm2 = |v: &[i8]| -> i128 { v.iter().map(|&x| i128::from(x) * i128::from(x)).sum() };
        if self.dim != other.dim {
            return Err(refuse(
                OP,
                format!(
                    "a vector of dimension {} and one of dimension {}",
                    self.dim, other.dim
                ),
            ));
        }
        if frac_bits > COS_FRAC_BITS {
            return Err(refuse(
                OP,
                format!("{frac_bits} binary places; at most {COS_FRAC_BITS}"),
            ));
        }
        let a = self.row(i)?;
        let na = norm2(a);
        if na == 0 {
            return Err(refuse(
                OP,
                format!("vector {i} is all zeros, and has no direction"),
            ));
        }
        let mut out = Vec::new();
        out.try_reserve_exact(other.len())
            .map_err(|_| Error::Overflow { operation: OP })?;
        for b in other.codes.chunks_exact(other.dim) {
            let nb = norm2(b);
            if nb == 0 {
                out.push(None);
                continue;
            }
            let dot: i128 = a
                .iter()
                .zip(b)
                .map(|(&x, &y)| i128::from(x) * i128::from(y))
                .sum();
            out.push(Some(cos_fixed(dot, na, nb, frac_bits)?));
        }
        Ok(out)
    }

    /// The dot product of the values the codes stand for, `s_i·s_j·(q_i · q_j)`, exact. Refused
    /// as `code_dot` is, and with `Overflow` when it is not a ratio of two `i128`.
    pub fn similarity(&self, i: usize, other: &Self, j: usize) -> Result<Rational, Error> {
        let dot = self.code_dot(i, other, j)?;
        let ((ma, ea), (mb, eb)) = (self.scale(i)?, other.scale(j)?);
        let m = (i128::from(ma) * i128::from(mb))
            .checked_mul(i128::from(dot))
            .ok_or(Error::Overflow {
                operation: OP_SIMILARITY,
            })?;
        dyadic(m, i64::from(ea) + i64::from(eb), OP_SIMILARITY)
    }

    /// How far the similarity may lie from the dot product of the vectors that were read:
    /// `s_i·s_j·(2‖q_i‖₁ + 2‖q_j‖₁ + d)/4`, exact. For the vectors `x`, `y` read,
    /// `|x · y − similarity| ≤ bound`. Refused as `similarity` is.
    pub fn bound(&self, i: usize, other: &Self, j: usize) -> Result<Rational, Error> {
        let (a, b) = self.pair(i, other, j)?;
        let norm1 = |v: &[i8]| -> i128 { v.iter().map(|&x| i128::from(x.unsigned_abs())).sum() };
        let d = i128::try_from(self.dim).map_err(|_| Error::Overflow {
            operation: OP_SIMILARITY,
        })?;
        let l = 2 * norm1(a) + 2 * norm1(b) + d;
        let ((ma, ea), (mb, eb)) = (self.scale(i)?, other.scale(j)?);
        let m = (i128::from(ma) * i128::from(mb))
            .checked_mul(l)
            .ok_or(Error::Overflow {
                operation: OP_SIMILARITY,
            })?;
        dyadic(m, i64::from(ea) + i64::from(eb) - 2, OP_SIMILARITY)
    }

    /// The bytes: a text line `int8 <len> <dim>`, padded with spaces so that the line and its
    /// line feed fill a multiple of 8 bytes; then each vector's scale, `m` as a `u32` and `e` as
    /// an `i32`, little-endian; then the codes, row-major, a byte each.
    pub fn bytes(&self) -> Vec<u8> {
        let head = header("int8", self.len(), self.dim);
        let mut out = Vec::with_capacity(head.len() + 8 * self.len() + self.codes.len());
        self.write(&mut |b| out.extend_from_slice(b));
        out
    }

    /// The bytes, a piece at a time, so a digest hashes them as they are written.
    fn write(&self, put: &mut impl FnMut(&[u8])) {
        put(header("int8", self.len(), self.dim).as_bytes());
        for &(m, e) in &self.scales {
            put(&m.to_le_bytes());
            put(&e.to_le_bytes());
        }
        let mut buffer = [0u8; 4096];
        for chunk in self.codes.chunks(buffer.len()) {
            for (b, &q) in buffer.iter_mut().zip(chunk) {
                *b = q.to_le_bytes()[0];
            }
            put(&buffer[..chunk.len()]);
        }
    }

    /// The SHA-256 of the bytes, in lowercase hex.
    pub fn digest(&self) -> String {
        let mut hasher = Sha256::new();
        self.write(&mut |b| hasher.update(b));
        hex(&hasher.finish())
    }

    /// The vectors whose bytes these are. Refused with `OutsideDomain`: a header that is not
    /// exactly as [`Int8Vectors::bytes`] writes it, a length that is not the header's, and a
    /// vector not in its canonical form (a scale mantissa outside `[2^23, 2^24)`, no code of
    /// ±127, a code of −128, or a vector of zeros whose scale is not `(0, 0)`).
    pub fn read(bytes: &[u8]) -> Result<Self, Error> {
        let (len, dim, start) = read_head(bytes, "int8", 1, OP_READ)?;
        let scales: Vec<(u32, i32)> = bytes[start..start + 8 * len]
            .as_chunks::<8>()
            .0
            .iter()
            .map(|c| {
                (
                    u32::from_le_bytes([c[0], c[1], c[2], c[3]]),
                    i32::from_le_bytes([c[4], c[5], c[6], c[7]]),
                )
            })
            .collect();
        let codes: Vec<i8> = bytes[start + 8 * len..]
            .iter()
            .map(|&b| i8::from_le_bytes([b]))
            .collect();
        for (r, &(m, e)) in scales.iter().enumerate() {
            let row = &codes[r * dim..(r + 1) * dim];
            let peak = row.iter().map(|q| q.unsigned_abs()).max().unwrap_or(0);
            let why = if row.contains(&i8::MIN) {
                Some("a code of -128".to_string())
            } else if peak == 0 && (m, e) != (0, 0) {
                Some(format!("a vector of zeros with the scale ({m}, {e})"))
            } else if peak != 0 && !(SCALE_MIN..2 * SCALE_MIN).contains(&m) {
                Some(format!("the scale mantissa {m}, outside [2^23, 2^24)"))
            } else if peak != 0 && peak != 127 {
                Some(format!("no code of ±127 (the largest is {peak})"))
            } else {
                None
            };
            if let Some(why) = why {
                return Err(refuse(
                    OP_READ,
                    format!("vector {r} is not canonical: {why}"),
                ));
            }
        }
        Ok(Self { dim, codes, scales })
    }
}

const OP16: &str = "int16 vectors";
const OP16_READ: &str = "int16 vectors read from bytes";
const OP16_SIMILARITY: &str = "the similarity of int16 vectors";

/// The largest magnitude of an int16 code.
const TOP16: u32 = 32_767;

/// Vectors of one dimension as int16 codes, each with one dyadic scale (VEC-INT16). Always in
/// its canonical form: equal vectors give equal codes, scales and bytes.
///
/// The laws of [`Int8Vectors`] hold with 32767 in place of 127. A vector's scale is `s = m·2^e`,
/// `2^23 ≤ m < 2^24`, the least such number with `32767·s ≥ peak`, the largest magnitude in the
/// vector; a value `x` is coded as `x / s` rounded to the nearest whole number, ties to even, so
/// every code lies in `[−32767, 32767]`, one of them is `±32767` and `−32768` never appears. A
/// vector of zeros has the codes 0 and the scale `(0, 0)`. Every value is within `s/2` of its
/// code's value, so [`Int16Vectors::similarity`] lies within [`Int16Vectors::bound`] of the dot
/// product of the vectors read, and for the same values that bound is never above
/// [`Int8Vectors::bound`]'s. The dot products of codes are taken in `i128`: only
/// [`Int16Vectors::code_dot`], which returns an `i64`, can be refused for its size.
///
/// # Example
///
/// ```
/// use fastwsp::ground::vec::Int16Vectors;
///
/// // Two vectors of dimension 2: (3, 4) and (6, 8), which point the same way.
/// let v = Int16Vectors::from_i64(2, &[3, 4, 6, 8])?;
/// assert_eq!(v.row(0)?, &[24575, 32767]);
/// assert_eq!(v.scale(0)?, (8388865, -36));
/// assert_eq!(v.cosine(0, &v, 1, 8)?, 256);
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Int16Vectors {
    dim: usize,
    codes: Vec<i16>,
    scales: Vec<(u32, i32)>,
}

impl Int16Vectors {
    fn from_dyadics(
        dim: usize,
        len: usize,
        values: impl Fn(usize) -> Dyadic,
    ) -> Result<Self, Error> {
        let rows = len / dim;
        let overflow = || Error::Overflow { operation: OP16 };
        let mut codes: Vec<i16> = Vec::new();
        codes.try_reserve_exact(len).map_err(|_| overflow())?;
        let mut scales = Vec::new();
        scales.try_reserve_exact(rows).map_err(|_| overflow())?;
        for r in 0..rows {
            let row = (r * dim..(r + 1) * dim).map(&values);
            let peak = row
                .clone()
                .filter_map(Dyadic::normal)
                .max_by(|x, y| x.1.cmp(&y.1).then(x.0.cmp(&y.0)));
            match peak {
                None => {
                    codes.extend(std::iter::repeat_n(0, dim));
                    scales.push((0, 0));
                }
                Some(peak) => {
                    let (m, e) = scale_of(peak, TOP16);
                    codes.extend(row.map(|x| code_of(x, m, e, TOP16) as i16));
                    scales.push((m, e));
                }
            }
        }
        Ok(Self { dim, codes, scales })
    }

    fn shape(dim: usize, len: usize) -> Result<(), Error> {
        if dim == 0 {
            return Err(refuse(OP16, "a vector has at least one dimension"));
        }
        if !len.is_multiple_of(dim) {
            return Err(refuse(
                OP16,
                format!(
                    "{} cannot be cut into vectors of dimension {dim}",
                    amount(len, "value")
                ),
            ));
        }
        Ok(())
    }

    /// The vectors `values` holds, `dim` values each, row-major, each value read exactly.
    /// Refused with `OutsideDomain`: `dim = 0`, a number of values that is not a multiple of
    /// `dim`, and a value that is not finite; with `Overflow` where the codes are more than
    /// memory can hold.
    pub fn from_f64(dim: usize, values: &[f64]) -> Result<Self, Error> {
        Self::shape(dim, values.len())?;
        if let Some(i) = values.iter().position(|x| !x.is_finite()) {
            return Err(refuse(
                OP16,
                format!("value {i} is {}, not finite", values[i]),
            ));
        }
        // Each value is read where it lies, twice (for the peak, then for the code).
        Self::from_dyadics(dim, values.len(), |i| Dyadic::of_finite(values[i]))
    }

    /// The vectors `values` holds, `dim` whole numbers each, row-major, read exactly at any size.
    /// Refused with `OutsideDomain`: `dim = 0`, and a number of values that is not a multiple of
    /// `dim`; with `Overflow` where the codes are more than memory can hold.
    pub fn from_i64(dim: usize, values: &[i64]) -> Result<Self, Error> {
        Self::shape(dim, values.len())?;
        Self::from_dyadics(dim, values.len(), |i| Dyadic::of_i64(values[i]))
    }

    /// The vectors `rows` holds sparsely, one list a vector of `(index, value)` pairs, the
    /// indices increasing and below `dim` and every value not listed 0, as
    /// [`crate::ground::lex::hashed_counts`] gives them. They are the vectors
    /// [`Int16Vectors::from_i64`] gives for the same values written out in full, with the same
    /// codes, scales and bytes. Refused with `OutsideDomain`: `dim = 0`, an index at or past
    /// `dim`, and an index not past the one before it in its row; and with `Overflow` where the
    /// codes are more than memory can hold.
    pub fn from_sparse(dim: usize, rows: &[Vec<(u64, i64)>]) -> Result<Self, Error> {
        if dim == 0 {
            return Err(refuse(OP16, "a vector has at least one dimension"));
        }
        for (r, row) in rows.iter().enumerate() {
            let mut last: Option<u64> = None;
            for &(i, _) in row {
                if usize::try_from(i).map_or(true, |i| i >= dim) {
                    return Err(refuse(
                        OP16,
                        format!("row {r}: index {i} is not below the dimension {dim}"),
                    ));
                }
                if let Some(l) = last.filter(|&l| i <= l) {
                    return Err(refuse(
                        OP16,
                        format!("row {r}: index {i} does not come after {l}"),
                    ));
                }
                last = Some(i);
            }
        }
        let overflow = || Error::Overflow { operation: OP16 };
        let len = rows.len().checked_mul(dim).ok_or_else(overflow)?;
        let mut codes: Vec<i16> = Vec::new();
        codes.try_reserve_exact(len).map_err(|_| overflow())?;
        let mut scales = Vec::new();
        scales
            .try_reserve_exact(rows.len())
            .map_err(|_| overflow())?;
        for row in rows {
            let start = codes.len();
            codes.resize(start + dim, 0);
            let peak = row
                .iter()
                .filter_map(|&(_, v)| Dyadic::of_i64(v).normal())
                .max_by(|x, y| x.1.cmp(&y.1).then(x.0.cmp(&y.0)));
            let Some(peak) = peak else {
                scales.push((0, 0));
                continue;
            };
            let (m, e) = scale_of(peak, TOP16);
            for &(i, v) in row {
                // Checked above: every index is below dim, so it is a usize.
                codes[start + i as usize] = code_of(Dyadic::of_i64(v), m, e, TOP16) as i16;
            }
            scales.push((m, e));
        }
        Ok(Self { dim, codes, scales })
    }

    /// The number of vectors.
    pub fn len(&self) -> usize {
        self.scales.len()
    }

    /// Whether there is no vector.
    pub fn is_empty(&self) -> bool {
        self.scales.is_empty()
    }

    /// The dimension of every vector.
    pub fn dim(&self) -> usize {
        self.dim
    }

    /// Every code, `len() · dim()` of them, row-major, in place.
    pub fn codes(&self) -> &[i16] {
        &self.codes
    }

    fn at(&self, i: usize) -> Result<usize, Error> {
        if i < self.len() {
            Ok(i)
        } else {
            Err(refuse(
                OP16,
                format!(
                    "there is no vector {i}: there {}",
                    match self.len() {
                        1 => "is 1".to_string(),
                        n => format!("are {n}"),
                    }
                ),
            ))
        }
    }

    /// The codes of vector `i`. Refused with `OutsideDomain` when there is no vector `i`.
    pub fn row(&self, i: usize) -> Result<&[i16], Error> {
        let i = self.at(i)?;
        Ok(&self.codes[i * self.dim..(i + 1) * self.dim])
    }

    /// The scale of vector `i`, `(m, e)` for `m·2^e`; `(0, 0)` for a vector of zeros. Refused
    /// with `OutsideDomain` when there is no vector `i`.
    pub fn scale(&self, i: usize) -> Result<(u32, i32), Error> {
        Ok(self.scales[self.at(i)?])
    }

    fn pair<'a>(
        &'a self,
        i: usize,
        other: &'a Self,
        j: usize,
    ) -> Result<(&'a [i16], &'a [i16]), Error> {
        if self.dim != other.dim {
            return Err(refuse(
                OP16,
                format!(
                    "a vector of dimension {} and one of dimension {}",
                    self.dim, other.dim
                ),
            ));
        }
        Ok((self.row(i)?, other.row(j)?))
    }

    /// The dot product of two rows of codes, in `i128`, which holds it at every dimension.
    fn dot(a: &[i16], b: &[i16]) -> i128 {
        a.iter()
            .zip(b)
            .map(|(&x, &y)| i128::from(i32::from(x) * i32::from(y)))
            .sum()
    }

    fn norm2(v: &[i16]) -> i128 {
        v.iter()
            .map(|&x| i128::from(i32::from(x) * i32::from(x)))
            .sum()
    }

    /// The dot product of the codes of vector `i` and of `other`'s vector `j`, exact. Refused
    /// with `OutsideDomain`: dimensions that differ, and a vector that is not there; with
    /// `Overflow` when it leaves `i64`, which no dimension below 8,590,458,905 reaches.
    pub fn code_dot(&self, i: usize, other: &Self, j: usize) -> Result<i64, Error> {
        let (a, b) = self.pair(i, other, j)?;
        narrow(Self::dot(a, b))
    }

    /// The cosine of the codes of vector `i` and of `other`'s vector `j`, in fixed point with
    /// `frac_bits` binary places: exactly [`cos_fixed`] of their dot product and squared norms,
    /// taken in `i128`, in which the scales cancel. Refused with `OutsideDomain` as `code_dot`
    /// is, and as `cos_fixed` is: a vector of zeros, and `frac_bits` past its limit.
    pub fn cosine(&self, i: usize, other: &Self, j: usize, frac_bits: u32) -> Result<i128, Error> {
        let (a, b) = self.pair(i, other, j)?;
        cos_fixed(Self::dot(a, b), Self::norm2(a), Self::norm2(b), frac_bits)
    }

    /// The cosine of vector `i`'s codes with each of `other`'s vectors, in order: each one
    /// [`Int16Vectors::cosine`] gives, and `None` for a vector of zeros in `other`. Refused with
    /// `OutsideDomain`: dimensions that differ, no vector `i`, a vector `i` of zeros, and
    /// `frac_bits` past [`COS_FRAC_BITS`]; with `Overflow` where the cosines are more than memory
    /// can hold.
    pub fn cosines(
        &self,
        i: usize,
        other: &Self,
        frac_bits: u32,
    ) -> Result<Vec<Option<i128>>, Error> {
        if self.dim != other.dim {
            return Err(refuse(
                OP16,
                format!(
                    "a vector of dimension {} and one of dimension {}",
                    self.dim, other.dim
                ),
            ));
        }
        let a = self.row(i)?;
        let na = Self::norm2(a);
        if na == 0 {
            return Err(refuse(
                OP16,
                format!("vector {i} is all zeros, and has no direction"),
            ));
        }
        if frac_bits > COS_FRAC_BITS {
            return Err(refuse(
                OP16,
                format!("{frac_bits} binary places; at most {COS_FRAC_BITS}"),
            ));
        }
        let mut out = Vec::new();
        out.try_reserve_exact(other.len())
            .map_err(|_| Error::Overflow { operation: OP16 })?;
        for b in other.codes.chunks_exact(other.dim) {
            let nb = Self::norm2(b);
            if nb == 0 {
                out.push(None);
                continue;
            }
            out.push(Some(cos_fixed(Self::dot(a, b), na, nb, frac_bits)?));
        }
        Ok(out)
    }

    /// The dot product of the values the codes stand for, `s_i·s_j·(q_i · q_j)`, exact. Refused
    /// as `row` is and for dimensions that differ, and with `Overflow` when it is not a ratio of
    /// two `i128`.
    pub fn similarity(&self, i: usize, other: &Self, j: usize) -> Result<Rational, Error> {
        let (a, b) = self.pair(i, other, j)?;
        let ((ma, ea), (mb, eb)) = (self.scales[i], other.scales[j]);
        let m = (i128::from(ma) * i128::from(mb))
            .checked_mul(Self::dot(a, b))
            .ok_or(Error::Overflow {
                operation: OP16_SIMILARITY,
            })?;
        dyadic(m, i64::from(ea) + i64::from(eb), OP16_SIMILARITY)
    }

    /// How far the similarity may lie from the dot product of the vectors that were read:
    /// `s_i·s_j·(2‖q_i‖₁ + 2‖q_j‖₁ + d)/4`, exact. For the vectors `x`, `y` read,
    /// `|x · y − similarity| ≤ bound`. Refused as `similarity` is.
    pub fn bound(&self, i: usize, other: &Self, j: usize) -> Result<Rational, Error> {
        let (a, b) = self.pair(i, other, j)?;
        let norm1 = |v: &[i16]| -> i128 { v.iter().map(|&x| i128::from(x.unsigned_abs())).sum() };
        let too_big = || Error::Overflow {
            operation: OP16_SIMILARITY,
        };
        let d = i128::try_from(self.dim).map_err(|_| too_big())?;
        let l = 2 * norm1(a) + 2 * norm1(b) + d;
        let ((ma, ea), (mb, eb)) = (self.scales[i], other.scales[j]);
        let m = (i128::from(ma) * i128::from(mb))
            .checked_mul(l)
            .ok_or_else(too_big)?;
        dyadic(m, i64::from(ea) + i64::from(eb) - 2, OP16_SIMILARITY)
    }

    /// The bytes: a text line `int16 <len> <dim>`, padded with spaces so that the line and its
    /// line feed fill a multiple of 8 bytes; then each vector's scale, `m` as a `u32` and `e` as
    /// an `i32`, little-endian; then the codes, row-major, each an `i16`, little-endian.
    pub fn bytes(&self) -> Vec<u8> {
        let head = header("int16", self.len(), self.dim);
        let mut out = Vec::with_capacity(head.len() + 8 * self.len() + 2 * self.codes.len());
        self.write(&mut |b| out.extend_from_slice(b));
        out
    }

    /// The bytes, a piece at a time, so a digest hashes them as they are written.
    fn write(&self, put: &mut impl FnMut(&[u8])) {
        put(header("int16", self.len(), self.dim).as_bytes());
        for &(m, e) in &self.scales {
            put(&m.to_le_bytes());
            put(&e.to_le_bytes());
        }
        let mut buffer = [0u8; 4096];
        for chunk in self.codes.chunks(buffer.len() / 2) {
            for (b, &q) in buffer.as_chunks_mut::<2>().0.iter_mut().zip(chunk) {
                b.copy_from_slice(&q.to_le_bytes());
            }
            put(&buffer[..2 * chunk.len()]);
        }
    }

    /// The SHA-256 of the bytes, in lowercase hex.
    pub fn digest(&self) -> String {
        let mut hasher = Sha256::new();
        self.write(&mut |b| hasher.update(b));
        hex(&hasher.finish())
    }

    /// The vectors whose bytes these are. Refused with `OutsideDomain`: a header that is not
    /// exactly as [`Int16Vectors::bytes`] writes it, a length that is not the header's, and a
    /// vector not in its canonical form (a code of −32768, a vector of zeros whose scale is not
    /// `(0, 0)`, a scale mantissa outside `[2^23, 2^24)`, or no code of ±32767).
    pub fn read(bytes: &[u8]) -> Result<Self, Error> {
        let (len, dim, start) = read_head(bytes, "int16", 2, OP16_READ)?;
        let scales: Vec<(u32, i32)> = bytes[start..start + 8 * len]
            .as_chunks::<8>()
            .0
            .iter()
            .map(|c| {
                (
                    u32::from_le_bytes([c[0], c[1], c[2], c[3]]),
                    i32::from_le_bytes([c[4], c[5], c[6], c[7]]),
                )
            })
            .collect();
        let codes: Vec<i16> = bytes[start + 8 * len..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&c| i16::from_le_bytes(c))
            .collect();
        for (r, &(m, e)) in scales.iter().enumerate() {
            let row = &codes[r * dim..(r + 1) * dim];
            let peak = row.iter().map(|q| q.unsigned_abs()).max().unwrap_or(0);
            let why = if row.contains(&i16::MIN) {
                Some("a code of -32768".to_string())
            } else if peak == 0 && (m, e) != (0, 0) {
                Some(format!("a vector of zeros with the scale ({m}, {e})"))
            } else if peak != 0 && !(SCALE_MIN..2 * SCALE_MIN).contains(&m) {
                Some(format!("the scale mantissa {m}, outside [2^23, 2^24)"))
            } else if peak != 0 && u32::from(peak) != TOP16 {
                Some(format!("no code of ±32767 (the largest is {peak})"))
            } else {
                None
            };
            if let Some(why) = why {
                return Err(refuse(
                    OP16_READ,
                    format!("vector {r} is not canonical: {why}"),
                ));
            }
        }
        Ok(Self { dim, codes, scales })
    }
}

/// A dot product of int16 codes as an `i64`, or `Overflow` where it leaves `i64`.
fn narrow(dot: i128) -> Result<i64, Error> {
    i64::try_from(dot).map_err(|_| Error::Overflow { operation: OP16 })
}

/// The header line of `len` vectors of dimension `dim` with codes of the kind `word`, padded with
/// spaces so that the line and its line feed fill a multiple of 8 bytes.
fn header(word: &str, len: usize, dim: usize) -> String {
    let mut head = format!("{word} {len} {dim}");
    while (head.len() + 1) % 8 != 0 {
        head.push(' ');
    }
    head.push('\n');
    head
}

/// The vectors' number, their dimension and where the scales begin, from bytes whose header is
/// exactly as [`header`] writes it for `word` and whose length is the header's, with codes of
/// `width` bytes; refused with `OutsideDomain` otherwise.
fn read_head(
    bytes: &[u8],
    word: &str,
    width: usize,
    operation: &'static str,
) -> Result<(usize, usize, usize), Error> {
    let lf = bytes
        .iter()
        .position(|&b| b == b'\n')
        .ok_or_else(|| refuse(operation, "there is no header line"))?;
    let head = std::str::from_utf8(&bytes[..lf])
        .map_err(|_| refuse(operation, "the header is not text"))?;
    let unread = || {
        refuse(
            operation,
            format!("the header {head:?} is not `{word} <len> <dim>`"),
        )
    };
    let words: Vec<&str> = head.trim_end_matches(' ').split(' ').collect();
    let [given, len, dim] = words[..] else {
        return Err(unread());
    };
    let number = |w: &str| -> Option<usize> {
        if w.is_empty()
            || !w.bytes().all(|b| b.is_ascii_digit())
            || (w.len() > 1 && w.starts_with('0'))
        {
            return None;
        }
        w.parse().ok()
    };
    let (Some(len), Some(dim)) = (number(len), number(dim)) else {
        return Err(unread());
    };
    if given != word || dim == 0 {
        return Err(unread());
    }
    let written = header(word, len, dim);
    if !bytes.starts_with(written.as_bytes()) {
        return Err(unread());
    }
    let start = written.len();
    let need = len
        .checked_mul(dim)
        .and_then(|c| c.checked_mul(width))
        .and_then(|c| len.checked_mul(8).and_then(|s| s.checked_add(c)))
        .and_then(|b| b.checked_add(start))
        .ok_or_else(|| refuse(operation, "the header's vectors do not fit in memory"))?;
    if bytes.len() != need {
        return Err(refuse(
            operation,
            format!("{} bytes where the header says {need}", bytes.len()),
        ));
    }
    Ok((len, dim, start))
}

/// `m·2^e` as a ratio of two `i128`, or `Overflow` for `operation`.
fn dyadic(m: i128, e: i64, operation: &'static str) -> Result<Rational, Error> {
    let too_big = || Error::Overflow { operation };
    if m == 0 {
        return Ok(Rational::ZERO);
    }
    if e >= 0 {
        if e > 126 {
            return Err(too_big());
        }
        return Ok(Rational::integer(
            m.checked_mul(1i128 << e).ok_or_else(too_big)?,
        ));
    }
    // Take the twos out of m first, so that only what is left needs a denominator.
    let twos = i64::from(m.trailing_zeros()).min(-e);
    let (m, e) = (m >> twos, e + twos);
    if e == 0 {
        return Ok(Rational::integer(m));
    }
    let shift = u32::try_from(-e).map_err(|_| too_big())?;
    if shift > 126 {
        return Err(too_big());
    }
    Rational::new(m, 1i128 << shift)
}

const OP_SPACE: &str = "a vector space";
const OP_MEET: &str = "a meeting of two vectors";

/// Whether `word` is a digest as the library writes one: 64 characters of `0-9a-f`.
fn is_digest(word: &str) -> bool {
    word.len() == 64 && word.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// How a token found its slot in a [`Space`] (VEC-SPACE): not by hashing, or by
/// [`crate::ground::lex::hashed_counts`] unsigned or signed.
///
/// # Example
///
/// ```
/// use fastwsp::ground::vec::Family;
///
/// assert_eq!(Family::read("fnv1a64-signed")?, Family::Fnv1a64Signed);
/// assert_eq!(Family::Unhashed.as_str(), "none");
/// assert!(Family::read("murmur").is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Family {
    /// Not by hashing: the slots were given, by a vocabulary or by whatever made the vectors.
    Unhashed,
    /// `hashed_counts` with `signed` false.
    Fnv1a64,
    /// `hashed_counts` with `signed` true.
    Fnv1a64Signed,
}

impl crate::Choice for Family {
    const OPERATION: &'static str = OP_SPACE;
    const ALL: &'static [Self] = &Self::ALL;
    const WORDS: &'static [&'static str] = &["none", "fnv1a64", "fnv1a64-signed"];

    fn read(word: &str) -> Result<Self, crate::Error> {
        Family::read(word)
    }
}

impl Family {
    /// Every family, in the order of their words.
    pub const ALL: [Family; 3] = [Self::Unhashed, Self::Fnv1a64, Self::Fnv1a64Signed];

    /// The family's word: `none`, `fnv1a64` or `fnv1a64-signed`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unhashed => "none",
            Self::Fnv1a64 => "fnv1a64",
            Self::Fnv1a64Signed => "fnv1a64-signed",
        }
    }

    /// The family whose word this is. Refused with `OutsideDomain` for any other word.
    pub fn read(word: &str) -> Result<Self, Error> {
        Self::ALL
            .into_iter()
            .find(|f| f.as_str() == word)
            .ok_or_else(|| {
                refuse(
                    OP_SPACE,
                    format!("{word:?} is not a family: none, fnv1a64 or fnv1a64-signed"),
                )
            })
    }
}

/// What a coordinate of a [`Space`] is (VEC-SPACE): a whole number in `i64`, an int8 code of
/// [`Int8Vectors`] or an int16 code of [`Int16Vectors`].
///
/// # Example
///
/// ```
/// use fastwsp::ground::vec::Coding;
///
/// assert_eq!(Coding::read("int16")?.top(), Some(32767));
/// assert_eq!(Coding::Counts.top(), None);
/// assert!(Coding::read("Int8").is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Coding {
    /// Whole numbers in `i64`: counts.
    Counts,
    /// Codes of [`Int8Vectors`], in `[−127, 127]`.
    Int8,
    /// Codes of [`Int16Vectors`], in `[−32767, 32767]`.
    Int16,
}

impl crate::Choice for Coding {
    const OPERATION: &'static str = OP_SPACE;
    const ALL: &'static [Self] = &Self::ALL;
    const WORDS: &'static [&'static str] = &["counts", "int8", "int16"];

    fn read(word: &str) -> Result<Self, crate::Error> {
        Coding::read(word)
    }
}

impl Coding {
    /// Every coding, in the order of their words.
    pub const ALL: [Coding; 3] = [Self::Counts, Self::Int8, Self::Int16];

    /// The coding's word: `counts`, `int8` or `int16`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Counts => "counts",
            Self::Int8 => "int8",
            Self::Int16 => "int16",
        }
    }

    /// The coding whose word this is. Refused with `OutsideDomain` for any other word.
    pub fn read(word: &str) -> Result<Self, Error> {
        Self::ALL
            .into_iter()
            .find(|c| c.as_str() == word)
            .ok_or_else(|| {
                refuse(
                    OP_SPACE,
                    format!("{word:?} is not a coding: counts, int8 or int16"),
                )
            })
    }

    /// The largest magnitude a coordinate may have: none for counts, 127 for int8 and 32767 for
    /// int16.
    pub const fn top(self) -> Option<i64> {
        match self {
            Self::Counts => None,
            Self::Int8 => Some(127),
            Self::Int16 => Some(32_767),
        }
    }
}

/// A space as a value (VEC-SPACE): the declaration of how texts became vectors. `splitter` is
/// the digest of the splitter whose pieces were the tokens, `rules` the digest of whatever else
/// decided the tokens or the vectors (a stop list, suffix rules, or what made vectors outside
/// the library), each or both absent; `family` how a token found its slot; `width` the number of
/// slots, which is the dimension; `coding` what a coordinate is. The library reads no language
/// data: the two digests are values handed in. A space is a declaration and not a proof: two
/// rows of one space carry equal declarations, never a proof that a row was made as declared;
/// [`Space::counts`] is the one path on which the library itself makes a row as declared.
///
/// The bytes are the text, six lines: `vec-space`, then `splitter`, `rules`, `family`, `width`
/// and `coding`, each with its value after one space (a digest, a word, a decimal number, or
/// `none` for an absent digest), each line ending in a line feed. Two spaces have one digest
/// exactly when their five fields are equal.
///
/// # Example
///
/// ```
/// use fastwsp::ground::vec::{Coding, Family, Space};
///
/// let hashed = Space::new(None, None, Family::Fnv1a64, 1024, Coding::Counts)?;
/// assert_eq!(hashed.counts(&["to", "be", "or", "not", "to", "be"])?, [(164, 3), (320, 2), (842, 1)]);
/// let signed = Space::new(None, None, Family::Fnv1a64Signed, 1024, Coding::Counts)?;
/// assert!(hashed.same(&signed).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Space {
    splitter: Option<String>,
    rules: Option<String>,
    family: Family,
    width: u64,
    coding: Coding,
}

impl Space {
    /// The space of these five fields. Refused with `OutsideDomain`: a `splitter` or `rules` that
    /// is not 64 characters of `0-9a-f`, and a `width` of 0.
    pub fn new(
        splitter: Option<&str>,
        rules: Option<&str>,
        family: Family,
        width: u64,
        coding: Coding,
    ) -> Result<Self, Error> {
        for (name, given) in [("splitter", splitter), ("rules", rules)] {
            if let Some(d) = given.filter(|d| !is_digest(d)) {
                return Err(refuse(
                    OP_SPACE,
                    format!("the {name} {d:?} is not a digest: 64 characters of 0-9a-f"),
                ));
            }
        }
        if width == 0 {
            return Err(refuse(
                OP_SPACE,
                "a width of 0: a space has at least one slot",
            ));
        }
        Ok(Self {
            splitter: splitter.map(String::from),
            rules: rules.map(String::from),
            family,
            width,
            coding,
        })
    }

    /// The digest of the splitter, if one was declared.
    pub fn splitter(&self) -> Option<&str> {
        self.splitter.as_deref()
    }

    /// The digest of the rules, if they were declared.
    pub fn rules(&self) -> Option<&str> {
        self.rules.as_deref()
    }

    /// How a token found its slot.
    pub fn family(&self) -> Family {
        self.family
    }

    /// The number of slots, which is the dimension.
    pub fn width(&self) -> u64 {
        self.width
    }

    /// What a coordinate is.
    pub fn coding(&self) -> Coding {
        self.coding
    }

    /// The text, six lines.
    pub fn text(&self) -> String {
        format!(
            "vec-space\nsplitter {}\nrules {}\nfamily {}\nwidth {}\ncoding {}\n",
            self.splitter().unwrap_or("none"),
            self.rules().unwrap_or("none"),
            self.family.as_str(),
            self.width,
            self.coding.as_str()
        )
    }

    /// The bytes: the text in UTF-8.
    pub fn bytes(&self) -> Vec<u8> {
        self.text().into_bytes()
    }

    /// The SHA-256 of the bytes, in lowercase hex.
    pub fn digest(&self) -> String {
        hex(&crate::ground::text::sha256(self.text().as_bytes()))
    }

    fn differ(operation: &'static str, a: &Self, b: &Self) -> Result<(), Error> {
        let (da, db) = (a.digest(), b.digest());
        if da == db {
            return Ok(());
        }
        Err(refuse(
            operation,
            format!("two spaces: {da} and {db}; vectors of different spaces do not meet"),
        ))
    }

    /// `Ok(())` exactly when the two spaces have one digest. Refused with `OutsideDomain`,
    /// naming both digests, otherwise.
    pub fn same(&self, other: &Space) -> Result<(), Error> {
        Self::differ(OP_SPACE, self, other)
    }

    /// The row the space declares for `tokens`, made by the library: under `fnv1a64` and
    /// `fnv1a64-signed`, [`crate::ground::lex::hashed_counts`] over the width, unsigned or signed,
    /// the counts before any coding. Refused with `OutsideDomain` under the family `none`, where
    /// the library cannot make the slots, and as `hashed_counts` refuses.
    pub fn counts<S: AsRef<str>>(&self, tokens: &[S]) -> Result<Vec<(u64, i64)>, Error> {
        let signed = match self.family {
            Family::Unhashed => {
                return Err(refuse(
                    OP_SPACE,
                    "the family none: the space does not say how a token finds its slot",
                ))
            }
            Family::Fnv1a64 => false,
            Family::Fnv1a64Signed => true,
        };
        crate::ground::lex::hashed_counts(tokens, self.width, signed)
    }

    fn holds(&self, coding: Coding, dim: usize) -> Result<(), Error> {
        if self.coding != coding {
            return Err(refuse(
                OP_SPACE,
                format!(
                    "the space's coding is {}, and these are {} codes",
                    self.coding.as_str(),
                    coding.as_str()
                ),
            ));
        }
        if u64::try_from(dim) != Ok(self.width) {
            return Err(refuse(
                OP_SPACE,
                format!(
                    "vectors of dimension {dim} in a space of width {}",
                    self.width
                ),
            ));
        }
        Ok(())
    }

    /// `Ok(())` exactly when the coding is `int8` and the vectors' dimension is the width; an
    /// empty set of that dimension is held. Refused with `OutsideDomain` otherwise.
    pub fn holds_int8(&self, vectors: &Int8Vectors) -> Result<(), Error> {
        self.holds(Coding::Int8, vectors.dim())
    }

    /// `Ok(())` exactly when the coding is `int16` and the vectors' dimension is the width; an
    /// empty set of that dimension is held. Refused with `OutsideDomain` otherwise.
    pub fn holds_int16(&self, vectors: &Int16Vectors) -> Result<(), Error> {
        self.holds(Coding::Int16, vectors.dim())
    }
}

/// What two rows of one space share (VEC-SPACE): the digest of their space, the number of slots
/// where neither row is 0, the least of them and the dot product over them. With no shared
/// slot the meeting is disjoint and there is no dot product: nothing was scored, which a dot
/// product of 0 over shared slots, a scored zero, is told from.
///
/// The bytes are the text, six lines: `vec-meeting`, then `space`, `verdict` (`disjoint` or
/// `scored`), `shared`, `first` and `dot`, each with its value after one space (`none` where
/// there is none), each line ending in a line feed.
///
/// # Example
///
/// ```
/// use fastwsp::ground::vec::{meet, Coding, Family, Space};
///
/// let s = Space::new(None, None, Family::Fnv1a64, 1024, Coding::Counts)?;
/// let zero = meet(&s, &[(3, 1), (5, 1)], &s, &[(3, 1), (5, -1)])?;
/// assert_eq!((zero.shared(), zero.first(), zero.dot()), (2, Some(3), Some(0)));
/// assert!(!zero.is_disjoint());
/// let apart = meet(&s, &[(3, 1)], &s, &[(5, 1)])?;
/// assert!(apart.is_disjoint() && apart.dot().is_none());
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Meeting {
    space: String,
    shared: u64,
    first: Option<u64>,
    dot: Option<i128>,
}

impl Meeting {
    /// The meeting of these four fields. It knows no width, so it takes any slot and any count;
    /// [`verify_meeting`] tells a false one. Refused with `OutsideDomain`: a `space` that is not
    /// 64 characters of `0-9a-f`, a `shared` of 0 with a `first` or a `dot`, and a `shared`
    /// above 0 with either missing.
    pub fn new(
        space: &str,
        shared: u64,
        first: Option<u64>,
        dot: Option<i128>,
    ) -> Result<Self, Error> {
        if !is_digest(space) {
            return Err(refuse(
                OP_MEET,
                format!("the space {space:?} is not a digest: 64 characters of 0-9a-f"),
            ));
        }
        if shared == 0 && (first.is_some() || dot.is_some()) {
            return Err(refuse(
                OP_MEET,
                "no shared slot, and yet a first slot or a dot product",
            ));
        }
        if shared > 0 && (first.is_none() || dot.is_none()) {
            return Err(refuse(
                OP_MEET,
                format!(
                    "{} with no first slot or no dot product",
                    amount(shared, "shared slot")
                ),
            ));
        }
        Ok(Self {
            space: space.into(),
            shared,
            first,
            dot,
        })
    }

    /// The one digest both spaces have.
    pub fn space(&self) -> &str {
        &self.space
    }

    /// The number of slots where neither row is 0.
    pub fn shared(&self) -> u64 {
        self.shared
    }

    /// The least shared slot, if there is one.
    pub fn first(&self) -> Option<u64> {
        self.first
    }

    /// The dot product over the shared slots, if there is one: `None` when nothing was scored.
    pub fn dot(&self) -> Option<i128> {
        self.dot
    }

    /// Whether no slot is shared.
    pub fn is_disjoint(&self) -> bool {
        self.shared == 0
    }

    /// The text, six lines.
    pub fn text(&self) -> String {
        let none = || "none".to_string();
        format!(
            "vec-meeting\nspace {}\nverdict {}\nshared {}\nfirst {}\ndot {}\n",
            self.space,
            if self.is_disjoint() {
                "disjoint"
            } else {
                "scored"
            },
            self.shared,
            self.first.map_or_else(none, |f| f.to_string()),
            self.dot.map_or_else(none, |d| d.to_string())
        )
    }

    /// The bytes: the text in UTF-8.
    pub fn bytes(&self) -> Vec<u8> {
        self.text().into_bytes()
    }

    /// The SHA-256 of the bytes, in lowercase hex.
    pub fn digest(&self) -> String {
        hex(&crate::ground::text::sha256(self.text().as_bytes()))
    }
}

/// Each entry of `row`, a row of `space`, in its place: the slots increasing and below the width,
/// no value past the coding's top.
fn in_place(space: &Space, name: &str, row: &[(u64, i64)]) -> Result<(), Error> {
    let top = space.coding.top().map(i64::unsigned_abs);
    let mut last: Option<u64> = None;
    for (k, &(slot, value)) in row.iter().enumerate() {
        let why = if slot >= space.width {
            format!("slot {slot} is not below the width {}", space.width)
        } else if let Some(l) = last.filter(|&l| slot <= l) {
            format!("slot {slot} does not come after {l}")
        } else if let Some(t) = top.filter(|&t| value.unsigned_abs() > t) {
            format!("the value {value} passes the coding's top, {t}")
        } else {
            last = Some(slot);
            continue;
        };
        return Err(refuse(OP_MEET, format!("row {name}, entry {k}: {why}")));
    }
    Ok(())
}

/// What row `a` of `space_a` and row `b` of `space_b` share: the slots where neither is 0, the
/// least of them and the exact dot product over them, or a disjoint meeting with no dot product
/// where there is none (VEC-SPACE). A row is `(slot, value)` pairs, the slots increasing, every
/// slot not listed 0, as [`crate::ground::lex::hashed_counts`] gives it; a listed 0 is in no
/// support. Refused with `OutsideDomain`, before a row is read, for two spaces whose digests
/// differ, naming both; then, row `a` and then row `b`, entry by entry, a slot at or past the
/// width, a slot not past the one before it, and a value past the coding's top; and with
/// `Overflow` when the dot product, taken exactly, lies outside `i128`.
///
/// # Example
///
/// ```
/// use fastwsp::ground::vec::{meet, verify_meeting, Coding, Family, Space};
///
/// let s = Space::new(None, None, Family::Fnv1a64, 1024, Coding::Counts)?;
/// let a = s.counts(&["to", "be", "or", "not", "to", "be"])?;
/// let b = s.counts(&["to", "be"])?;
/// let m = meet(&s, &a, &s, &b)?;
/// assert_eq!((m.shared(), m.first(), m.dot()), (2, Some(164), Some(5)));
/// assert!(verify_meeting(&s, &a, &s, &b, &m)?.is_empty());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn meet(
    space_a: &Space,
    a: &[(u64, i64)],
    space_b: &Space,
    b: &[(u64, i64)],
) -> Result<Meeting, Error> {
    Space::differ(OP_MEET, space_a, space_b)?;
    in_place(space_a, "a", a)?;
    in_place(space_b, "b", b)?;
    // Two cursors. The sum is held as a wrapped i128 and the count of its wraps: each product is
    // at most 2^126 in magnitude, so one addition wraps at most once, and the sum lies in i128
    // exactly when the wraps cancel.
    let (mut i, mut j) = (0, 0);
    let (mut shared, mut first, mut sum, mut wraps) = (0u64, None, 0i128, 0i64);
    while i < a.len() && j < b.len() {
        let ((sa, va), (sb, vb)) = (a[i], b[j]);
        match sa.cmp(&sb) {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => {
                if va != 0 && vb != 0 {
                    let p = i128::from(va) * i128::from(vb);
                    let (s, wrapped) = sum.overflowing_add(p);
                    if wrapped {
                        wraps += if p > 0 { 1 } else { -1 };
                    }
                    sum = s;
                    shared += 1;
                    first = first.or(Some(sa));
                }
                (i, j) = (i + 1, j + 1);
            }
        }
    }
    if wraps != 0 {
        return Err(Error::Overflow { operation: OP_MEET });
    }
    Ok(Meeting {
        space: space_a.digest(),
        shared,
        first,
        dot: (shared > 0).then_some(sum),
    })
}

/// The reasons `meeting` is not what row `a` of `space_a` and row `b` of `space_b` share, empty
/// when it holds (VEC-SPACE), checked without [`meet`]: each space's digest is written afresh
/// from its five fields, each entry of `a` is looked up in `b`, and the products are summed in
/// two parts. Refused as `meet` refuses.
///
/// # Example
///
/// ```
/// use fastwsp::ground::vec::{meet, verify_meeting, Coding, Family, Meeting, Space};
///
/// let s = Space::new(None, None, Family::Fnv1a64, 1024, Coding::Counts)?;
/// let (a, b) = ([(3, 1), (5, 1)], [(3, 1), (5, -1)]);
/// assert!(verify_meeting(&s, &a, &s, &b, &meet(&s, &a, &s, &b)?)?.is_empty());
/// let disjoint = Meeting::new(&s.digest(), 0, None, None)?;
/// assert!(!verify_meeting(&s, &a, &s, &b, &disjoint)?.is_empty());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn verify_meeting(
    space_a: &Space,
    a: &[(u64, i64)],
    space_b: &Space,
    b: &[(u64, i64)],
    meeting: &Meeting,
) -> Result<Vec<String>, Error> {
    let digest = |s: &Space| {
        let (splitter, rules) = (s.splitter().unwrap_or("none"), s.rules().unwrap_or("none"));
        let (family, width, coding) = (s.family().as_str(), s.width(), s.coding().as_str());
        let text = format!(
            "vec-space\nsplitter {splitter}\nrules {rules}\nfamily {family}\nwidth {width}\ncoding {coding}\n"
        );
        hex(&crate::ground::text::sha256(text.as_bytes()))
    };
    let (da, db) = (digest(space_a), digest(space_b));
    if da != db {
        return Err(refuse(OP_MEET, format!("the spaces {da} and {db} differ")));
    }
    let mut reasons = Vec::new();
    if meeting.space() != da {
        reasons.push(format!("the meeting names the space {}", meeting.space()));
    }
    let top = match space_a.coding().as_str() {
        "int8" => 127,
        "int16" => 32_767,
        _ => u64::MAX,
    };
    for (name, row) in [("a", a), ("b", b)] {
        for (k, &(slot, value)) in row.iter().enumerate() {
            let after = k == 0 || slot > row[k - 1].0;
            if slot >= space_a.width() || !after || value.unsigned_abs() > top {
                let why = format!("row {name}, entry {k}, ({slot}, {value}), is out of place");
                return Err(refuse(OP_MEET, why));
            }
        }
    }
    let find = |r: &[(u64, i64)], s| r.binary_search_by_key(&s, |e| e.0).map_or(0, |k| r[k].1);
    let word = |v: Option<i128>| v.map_or("none".to_string(), |x| x.to_string());
    let outside_both = meeting
        .first()
        .filter(|&f| find(a, f) == 0 || find(b, f) == 0);
    if let Some(f) = outside_both {
        reasons.push(format!("slot {f} is not one where neither row is 0"));
    }
    let (mut count, mut least, mut low, mut high) = (0u64, None, 0i128, 0i128);
    for &(slot, x) in a {
        let p = i128::from(x) * i128::from(find(b, slot));
        if p != 0 {
            (low, high) = (low + (p & ((1 << 64) - 1)), high + (p >> 64));
            (count, least) = (count + 1, least.or(Some(slot)));
        }
    }
    if count != meeting.shared() {
        let n = amount(count, "shared slot");
        reasons.push(format!("{n}, where the meeting says {}", meeting.shared()));
    }
    if least != meeting.first() {
        let (l, f) = (
            word(least.map(i128::from)),
            word(meeting.first().map(i128::from)),
        );
        reasons.push(format!("the least shared slot is {l}, not {f}"));
    }
    // The sum is high·2^64 + low, with low carried into high, which then lies in [−2^63, 2^63)
    // exactly when the sum lies in i128.
    let high = high + (low >> 64);
    if !(-(1 << 63)..1 << 63).contains(&high) {
        return Err(Error::Overflow { operation: OP_MEET });
    }
    let sum = (count > 0).then(|| high * (1 << 64) + (low & ((1 << 64) - 1)));
    if sum != meeting.dot() {
        let (s, d) = (word(sum), word(meeting.dot()));
        reasons.push(format!("the dot product is {s}, not {d}"));
    }
    Ok(reasons)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::seed::{Seed, Stream};

    fn exact(x: f64) -> Rational {
        Rational::from_f64(x).unwrap()
    }

    /// `m·2^e` exactly, for the scales these tests draw (|e| ≤ 100).
    fn scale_value(m: u32, e: i32) -> Rational {
        dyadic(i128::from(m), i64::from(e), OP_SIMILARITY).unwrap()
    }

    #[test]
    fn the_scale_is_the_least_24_bit_dyadic_that_holds_the_peak_and_the_peak_codes_to_127() {
        let mut seed = Seed(66).stream("vector");
        for _ in 0..2_000 {
            let d = 1 + (seed.next_u64() % 16) as usize;
            let values: Vec<f64> = (0..d)
                .map(|_| {
                    let u = (seed.next_u64() >> 11) as f64 / (1u64 << 53) as f64;
                    let e = (seed.next_u64() % 41) as i32 - 20;
                    (u - 0.5) * 2f64.powi(e)
                })
                .collect();
            let v = Int8Vectors::from_f64(d, &values).unwrap();
            let (m, e) = v.scale(0).unwrap();
            let peak = values.iter().map(|x| exact(x.abs())).max().unwrap();
            if peak == Rational::ZERO {
                assert_eq!((m, e), (0, 0));
                continue;
            }
            assert!((SCALE_MIN..2 * SCALE_MIN).contains(&m));
            let s = scale_value(m, e);
            let r127 = Rational::integer(127);
            assert!(s.checked_mul(&r127).unwrap() >= peak);
            // The 24-bit dyadic just below s does not hold the peak.
            let below = if m == SCALE_MIN {
                scale_value(2 * SCALE_MIN - 1, e - 1)
            } else {
                scale_value(m - 1, e)
            };
            assert!(below.checked_mul(&r127).unwrap() < peak);
            let row = v.row(0).unwrap();
            assert_eq!(row.iter().map(|q| q.unsigned_abs()).max(), Some(127));
            // Each code is the value over s rounded to nearest, ties to even.
            let half = Rational::new(1, 2).unwrap();
            for (x, &q) in values.iter().zip(row) {
                let t = exact(*x).checked_div(&s).unwrap();
                let off = t
                    .checked_sub(&Rational::integer(q.into()))
                    .unwrap()
                    .checked_abs()
                    .unwrap();
                assert!(off <= half, "{x} coded {q} at {m}·2^{e}");
                if off == half {
                    assert_eq!(q % 2, 0);
                }
            }
        }
    }

    #[test]
    fn the_similarity_lies_within_the_bound_of_the_dot_product_read() {
        let mut seed = Seed(67).stream("vector");
        let mut held = 0;
        for _ in 0..1_000 {
            let d = 1 + (seed.next_u64() % 24) as usize;
            let draw = |seed: &mut Stream| -> f64 {
                // Multiples of 2^-20 in (-1, 1), so the exact dot product is a Rational.
                ((seed.next_u64() % (1 << 21)) as i64 - (1 << 20)) as f64 / f64::from(1 << 20)
            };
            let x: Vec<f64> = (0..d).map(|_| draw(&mut seed)).collect();
            let y: Vec<f64> = (0..d).map(|_| draw(&mut seed)).collect();
            let (a, b) = (
                Int8Vectors::from_f64(d, &x).unwrap(),
                Int8Vectors::from_f64(d, &y).unwrap(),
            );
            let dot = x
                .iter()
                .zip(&y)
                .map(|(p, q)| exact(*p).checked_mul(&exact(*q)).unwrap())
                .fold(Rational::ZERO, |s, t| s.checked_add(&t).unwrap());
            let sim = a.similarity(0, &b, 0).unwrap();
            let bound = a.bound(0, &b, 0).unwrap();
            assert!(dot.checked_sub(&sim).unwrap().checked_abs().unwrap() <= bound);
            held += 1;
        }
        assert_eq!(held, 1_000);
    }

    #[test]
    fn a_ranking_the_bounds_separate_is_the_ranking_of_the_vectors_read() {
        let mut seed = Seed(68).stream("vector");
        let d = 32;
        let draw = |seed: &mut Stream| -> Vec<f64> {
            (0..d)
                .map(|_| ((seed.next_u64() % 4097) as i64 - 2048) as f64 / 2048.0)
                .collect()
        };
        let mut decided = 0;
        for _ in 0..500 {
            let (x, y, z) = (draw(&mut seed), draw(&mut seed), draw(&mut seed));
            let mut all = x.clone();
            all.extend(&y);
            all.extend(&z);
            let v = Int8Vectors::from_f64(d, &all).unwrap();
            let exact_dot = |p: &[f64], q: &[f64]| {
                p.iter()
                    .zip(q)
                    .map(|(a, b)| exact(*a).checked_mul(&exact(*b)).unwrap())
                    .fold(Rational::ZERO, |s, t| s.checked_add(&t).unwrap())
            };
            let (sab, bab) = (v.similarity(0, &v, 1).unwrap(), v.bound(0, &v, 1).unwrap());
            let (sac, bac) = (v.similarity(0, &v, 2).unwrap(), v.bound(0, &v, 2).unwrap());
            if sab.checked_sub(&bab).unwrap() > sac.checked_add(&bac).unwrap() {
                assert!(exact_dot(&x, &y) > exact_dot(&x, &z));
                decided += 1;
            } else if sac.checked_sub(&bac).unwrap() > sab.checked_add(&bab).unwrap() {
                assert!(exact_dot(&x, &z) > exact_dot(&x, &y));
                decided += 1;
            }
        }
        assert!(decided > 100, "{decided}");
    }

    #[test]
    fn the_cosine_is_cos_fixed_of_the_codes_and_the_scales_cancel() {
        let v = Int8Vectors::from_f64(3, &[1.0, 2.0, 3.0, 100.0, 200.0, 300.0, -3.0, 0.5, 0.0])
            .unwrap();
        // The first two are one direction at two sizes: the same codes, other scales.
        assert_eq!(v.row(0).unwrap(), v.row(1).unwrap());
        assert_ne!(v.scale(0).unwrap(), v.scale(1).unwrap());
        assert_eq!(v.cosine(0, &v, 1, 16).unwrap(), 1 << 16);
        let (a, b) = (v.row(0).unwrap(), v.row(2).unwrap());
        let dot: i128 = a
            .iter()
            .zip(b)
            .map(|(&x, &y)| i128::from(x) * i128::from(y))
            .sum();
        let n = |r: &[i8]| -> i128 { r.iter().map(|&x| i128::from(x) * i128::from(x)).sum() };
        assert_eq!(
            v.cosine(0, &v, 2, 30).unwrap(),
            cos_fixed(dot, n(a), n(b), 30).unwrap()
        );
        assert_eq!(v.code_dot(0, &v, 2).unwrap(), dot as i64);
    }

    #[test]
    fn whole_numbers_read_as_floats_and_as_integers_give_the_same_codes() {
        let mut seed = Seed(69).stream("vector");
        for _ in 0..500 {
            let ints: Vec<i64> = (0..8)
                .map(|_| (seed.next_u64() % (1 << 40)) as i64 - (1 << 39))
                .collect();
            let floats: Vec<f64> = ints.iter().map(|&n| n as f64).collect();
            assert_eq!(
                Int8Vectors::from_i64(4, &ints).unwrap(),
                Int8Vectors::from_f64(4, &floats).unwrap()
            );
        }
        // Past 2^53 only the integer path is exact, and it holds every i64.
        let big = Int8Vectors::from_i64(2, &[i64::MIN, i64::MAX]).unwrap();
        assert_eq!(big.row(0).unwrap(), &[-127, 127]);
    }

    #[test]
    fn sparse_rows_give_the_vectors_their_values_written_out_give() {
        let mut seed = Seed(70).stream("vector");
        for _ in 0..500 {
            let dim = 1 + (seed.next_u64() % 40) as usize;
            let mut rows: Vec<Vec<(u64, i64)>> = Vec::new();
            for _ in 0..1 + seed.next_u64() % 5 {
                let mut row = Vec::new();
                for i in 0..dim as u64 {
                    if !seed.next_u64().is_multiple_of(4) {
                        continue;
                    }
                    let v = match seed.next_u64() % 8 {
                        0 => 0,
                        1 => i64::MIN,
                        2 => i64::MAX,
                        _ => (seed.next_u64() % (1 << 20)) as i64 - (1 << 19),
                    };
                    row.push((i, v));
                }
                rows.push(row);
            }
            let mut dense = vec![0_i64; rows.len() * dim];
            for (r, row) in rows.iter().enumerate() {
                for &(i, v) in row {
                    dense[r * dim + i as usize] = v;
                }
            }
            let sparse = Int8Vectors::from_sparse(dim, &rows).unwrap();
            assert_eq!(sparse, Int8Vectors::from_i64(dim, &dense).unwrap());
            assert_eq!(
                sparse.bytes(),
                Int8Vectors::from_i64(dim, &dense).unwrap().bytes()
            );
        }
        // The hashing trick's counts go in as they come out.
        let tokens = ["the", "cat", "sat", "on", "the", "mat", "and", "the", "cat"];
        let counts = crate::ground::lex::hashed_counts(&tokens, 16, true).unwrap();
        let mut dense = vec![0_i64; 16];
        for &(i, c) in &counts {
            dense[i as usize] = c;
        }
        assert_eq!(
            Int8Vectors::from_sparse(16, &[counts]).unwrap(),
            Int8Vectors::from_i64(16, &dense).unwrap()
        );
        // No rows are no vectors, and an empty row is a vector of zeros.
        assert!(Int8Vectors::from_sparse(3, &[]).unwrap().is_empty());
        let zero = Int8Vectors::from_sparse(3, &[vec![], vec![(1, 0)]]).unwrap();
        assert_eq!(zero, Int8Vectors::from_i64(3, &[0; 6]).unwrap());
    }

    #[test]
    fn sparse_rows_out_of_place_or_order_or_memory_are_refused() {
        let outside = |r: Result<Int8Vectors, Error>| matches!(r, Err(Error::OutsideDomain { .. }));
        assert!(outside(Int8Vectors::from_sparse(0, &[])));
        assert!(outside(Int8Vectors::from_sparse(3, &[vec![(3, 1)]])));
        assert!(outside(Int8Vectors::from_sparse(3, &[vec![(u64::MAX, 1)]])));
        assert!(outside(Int8Vectors::from_sparse(
            3,
            &[vec![(1, 1), (1, 2)]]
        )));
        assert!(outside(Int8Vectors::from_sparse(
            3,
            &[vec![], vec![(2, 1), (0, 2)]]
        )));
        let overflow = |r: Result<Int8Vectors, Error>| matches!(r, Err(Error::Overflow { .. }));
        // The codes would number past usize, or past what an allocation may hold.
        assert!(overflow(Int8Vectors::from_sparse(
            usize::MAX,
            &[vec![], vec![]]
        )));
        assert!(overflow(Int8Vectors::from_sparse(
            usize::MAX / 2 + 2,
            &[vec![]]
        )));
    }

    #[test]
    fn cosines_are_each_cosine_in_order_and_none_for_zeros() {
        let mut seed = Seed(71).stream("vector");
        for _ in 0..200 {
            let dim = 1 + (seed.next_u64() % 20) as usize;
            let rows = (seed.next_u64() % 8) as usize;
            let values: Vec<i64> = (0..dim * rows)
                .map(|_| match seed.next_u64() % 3 {
                    0 => 0,
                    _ => (seed.next_u64() % 2001) as i64 - 1000,
                })
                .collect();
            let other = Int8Vectors::from_i64(dim, &values).unwrap();
            let one: Vec<i64> = (0..dim).map(|k| k as i64 - 3).collect();
            let v = Int8Vectors::from_i64(dim, &one).unwrap();
            if v.row(0).unwrap().iter().all(|&q| q == 0) {
                continue;
            }
            for f in [0, 16, COS_FRAC_BITS] {
                let got = v.cosines(0, &other, f).unwrap();
                let want: Vec<Option<i128>> = (0..other.len())
                    .map(|j| v.cosine(0, &other, j, f).ok())
                    .collect();
                assert_eq!(got, want);
            }
        }
        let v = Int8Vectors::from_i64(2, &[3, 4, 0, 0]).unwrap();
        assert_eq!(v.cosines(0, &v, 16).unwrap(), [Some(65_536), None]);
        let refused =
            |r: Result<Vec<Option<i128>>, Error>| matches!(r, Err(Error::OutsideDomain { .. }));
        assert!(refused(v.cosines(1, &v, 16)));
        assert!(refused(v.cosines(2, &v, 16)));
        assert!(refused(v.cosines(0, &v, COS_FRAC_BITS + 1)));
        let w = Int8Vectors::from_i64(3, &[1, 2, 3]).unwrap();
        assert!(refused(v.cosines(0, &w, 16)));
        assert!(v
            .cosines(0, &Int8Vectors::from_i64(2, &[]).unwrap(), 16)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn the_digest_is_the_sha256_of_the_bytes_at_every_size() {
        for (dim, rows) in [(1, 0), (3, 1), (4096, 1), (4097, 2), (100, 123)] {
            let values: Vec<i64> = (0..dim * rows)
                .map(|i| (i as i64 * 7919) % 1001 - 500)
                .collect();
            let v = Int8Vectors::from_i64(dim, &values).unwrap();
            assert_eq!(v.digest(), hex(&crate::ground::text::sha256(&v.bytes())));
        }
    }

    #[test]
    fn a_scale_that_rounds_up_to_2_pow_24_moves_to_the_next_exponent() {
        // peak/127 = 2^24 − 1/127: the least 24-bit m at e = 0 would be 2^24.
        let v = Int8Vectors::from_i64(1, &[127 * (1 << 24) - 1]).unwrap();
        assert_eq!(v.scale(0).unwrap(), (SCALE_MIN, 1));
        assert_eq!(v.row(0).unwrap(), &[127]);
    }

    #[test]
    fn ties_round_to_even_and_tiny_values_to_zero() {
        // Peak 127 gives s = 1 (m = 2^23, e = −23); 2.5 is a tie and codes to 2, 3.5 to 4.
        let v = Int8Vectors::from_f64(5, &[127.0, 2.5, 3.5, -2.5, 1e-300]).unwrap();
        assert_eq!(v.scale(0).unwrap(), (SCALE_MIN, -23));
        assert_eq!(v.row(0).unwrap(), &[127, 2, 4, -2, 0]);
        // Subnormal and huge vectors keep their exponent in i32.
        let tiny = Int8Vectors::from_f64(2, &[f64::from_bits(1), -f64::from_bits(3)]).unwrap();
        assert_eq!(tiny.row(0).unwrap(), &[42, -127]);
        let huge = Int8Vectors::from_f64(1, &[f64::MAX]).unwrap();
        assert_eq!(huge.row(0).unwrap(), &[127]);
        assert!(huge.scale(0).unwrap().1 > 990);
    }

    #[test]
    fn zeros_have_no_scale_and_no_direction() {
        let v = Int8Vectors::from_f64(3, &[0.0, -0.0, 0.0, 1.0, 0.0, 0.0]).unwrap();
        assert_eq!(v.scale(0).unwrap(), (0, 0));
        assert_eq!(v.row(0).unwrap(), &[0, 0, 0]);
        assert_eq!(v.similarity(0, &v, 1).unwrap(), Rational::ZERO);
        assert_eq!(v.bound(0, &v, 1).unwrap(), Rational::ZERO);
        assert!(matches!(
            v.cosine(0, &v, 1, 16),
            Err(Error::OutsideDomain { .. })
        ));
    }

    #[test]
    fn what_cannot_be_read_or_held_is_refused() {
        let refused = |r: Result<Int8Vectors, Error>| matches!(r, Err(Error::OutsideDomain { .. }));
        assert!(refused(Int8Vectors::from_f64(0, &[])));
        assert!(refused(Int8Vectors::from_f64(2, &[1.0, 2.0, 3.0])));
        assert!(refused(Int8Vectors::from_f64(1, &[f64::NAN])));
        assert!(refused(Int8Vectors::from_f64(1, &[f64::INFINITY])));
        assert!(refused(Int8Vectors::from_i64(0, &[])));
        let empty = Int8Vectors::from_f64(4, &[]).unwrap();
        assert!(empty.is_empty());
        assert_eq!(empty.dim(), 4);
        let v = Int8Vectors::from_f64(2, &[1.0, 2.0]).unwrap();
        let w = Int8Vectors::from_f64(3, &[1.0, 2.0, 3.0]).unwrap();
        assert!(matches!(
            v.code_dot(0, &w, 0),
            Err(Error::OutsideDomain { .. })
        ));
        assert!(matches!(v.row(1), Err(Error::OutsideDomain { .. })));
        assert!(matches!(v.scale(1), Err(Error::OutsideDomain { .. })));
        // Values near 1e-30 have scales near 2^-130: their product needs a denominator past i128.
        let t = Int8Vectors::from_f64(1, &[1e-30]).unwrap();
        assert!(matches!(
            t.similarity(0, &t, 0),
            Err(Error::Overflow { .. })
        ));
        assert!(matches!(t.bound(0, &t, 0), Err(Error::Overflow { .. })));
        let h = Int8Vectors::from_f64(1, &[1e30]).unwrap();
        assert!(matches!(
            h.similarity(0, &h, 0),
            Err(Error::Overflow { .. })
        ));
    }

    #[test]
    fn the_bytes_read_back_and_nothing_but_the_canonical_form_is_read() {
        let v =
            Int8Vectors::from_f64(3, &[1.0, -2.0, 0.25, 0.0, 0.0, 0.0, 5.0, 5.0, -5.0]).unwrap();
        let bytes = v.bytes();
        assert_eq!(&bytes[..8], b"int8 3 3");
        assert_eq!(bytes.iter().position(|&b| b == b'\n'), Some(15));
        assert_eq!(bytes.len(), 16 + 3 * 8 + 9);
        assert_eq!(Int8Vectors::read(&bytes).unwrap(), v);
        assert_eq!(v.digest().len(), 64);
        // The codes, row-major, are the bytes' last places.
        assert_eq!(v.codes().len(), 9);
        assert!(v
            .codes()
            .iter()
            .zip(&bytes[16 + 24..])
            .all(|(&q, &b)| q.to_le_bytes()[0] == b));
        let refused = |b: &[u8]| matches!(Int8Vectors::read(b), Err(Error::OutsideDomain { .. }));
        let codes = 16 + 24;
        let with = |at: usize, byte: u8| {
            let mut b = bytes.clone();
            b[at] = byte;
            b
        };
        // A code of -128, a largest code below 127, zeros with a scale, a mantissa out of range.
        assert!(refused(&with(codes, 0x80)));
        assert!(refused(&with(codes + 1, 0)));
        assert!(refused(&with(16 + 8, 1)));
        assert!(refused(&with(16 + 3, 0x02)));
        // A header not as written, a length not the header's.
        assert!(refused(&with(0, b'I')));
        assert!(refused(&with(7, b'4')));
        assert!(refused(&bytes[..bytes.len() - 1]));
        assert!(refused(b"int8 01 3      \n"));
        assert!(refused(b"int8 0 0       \n"));
        assert!(refused(b"int8 0 3\n"));
        assert_eq!(
            Int8Vectors::read(b"int8 0 3       \n").unwrap(),
            Int8Vectors::from_f64(3, &[]).unwrap()
        );
        assert!(refused(b""));
        // A header as written whose vectors could not fit in memory.
        let too_many = |len: usize, dim: usize| {
            matches!(Int8Vectors::read(header("int8", len, dim).as_bytes()),
                Err(Error::OutsideDomain { reason, .. }) if reason.contains("do not fit in memory"))
        };
        assert!(too_many(usize::MAX, usize::MAX));
        assert!(too_many(usize::MAX / 2 + 1, 2));
    }
}

#[cfg(test)]
mod int16_tests {
    use super::*;
    use crate::ground::seed::{Seed, Stream};

    fn unhex(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect()
    }

    fn exact(x: f64) -> Rational {
        Rational::from_f64(x).unwrap()
    }

    fn scale_value(m: u32, e: i32) -> Rational {
        dyadic(i128::from(m), i64::from(e), OP16_SIMILARITY).unwrap()
    }

    fn rows(v: &Int16Vectors) -> Vec<(Vec<i16>, (u32, i32))> {
        (0..v.len())
            .map(|i| (v.row(i).unwrap().to_vec(), v.scale(i).unwrap()))
            .collect()
    }

    fn outside<T: std::fmt::Debug>(r: Result<T, Error>) -> String {
        match r {
            Err(Error::OutsideDomain { reason, .. }) => reason,
            other => panic!("not OutsideDomain: {other:?}"),
        }
    }

    fn overflow<T: std::fmt::Debug>(r: Result<T, Error>) -> &'static str {
        match r {
            Err(Error::Overflow { operation }) => operation,
            other => panic!("not Overflow: {other:?}"),
        }
    }

    #[test]
    fn int16_worked_example_e1_to_the_byte_and_the_digest() {
        let v = Int16Vectors::from_i64(2, &[3, 4, 6, 8]).unwrap();
        assert_eq!(
            rows(&v),
            [
                (vec![24575, 32767], (8_388_865, -36)),
                (vec![24575, 32767], (8_388_865, -35))
            ]
        );
        let bytes = unhex(concat!(
            "696e743136203220322020202020200a",
            "01018000dcffffff01018000ddffffff",
            "ff5fff7fff5fff7f"
        ));
        assert_eq!(v.bytes(), bytes);
        assert_eq!(v.bytes().len(), 40);
        let digest = "452806e6a126d105104a10c4b20c4e5338b799691ccabbf961d797b4bdbcc920";
        assert_eq!(v.digest(), digest);
        assert_eq!(hex(&crate::ground::text::sha256(&bytes)), digest);
        assert_eq!(v.code_dot(0, &v, 1).unwrap(), 1_677_606_914);
        assert_eq!(v.cosine(0, &v, 1, 8).unwrap(), 256);
        assert_eq!(v.cosine(0, &v, 1, 62).unwrap(), 4_611_686_018_427_387_904);
        assert_eq!(
            v.similarity(0, &v, 1).unwrap().to_string(),
            "59029162642577681293825/1180591620717411303424"
        );
        assert_eq!(
            v.bound(0, &v, 1).unwrap().to_string(),
            "8070733926009584125/4722366482869645213696"
        );
        // The true dot product, 50, lies within the bound of the similarity.
        let (s, b) = (v.similarity(0, &v, 1).unwrap(), v.bound(0, &v, 1).unwrap());
        assert!(
            Rational::integer(50)
                .checked_sub(&s)
                .unwrap()
                .checked_abs()
                .unwrap()
                <= b
        );
        // The int8 codes of the same input, and their wider bound.
        let w = Int8Vectors::from_i64(2, &[3, 4, 6, 8]).unwrap();
        assert_eq!(w.row(0).unwrap(), &[95, 127]);
        assert_eq!(
            w.bound(0, &w, 1).unwrap().to_string(),
            "31809175218089845/72057594037927936"
        );
        assert!(b < w.bound(0, &w, 1).unwrap());
        assert_eq!(Int16Vectors::read(&bytes).unwrap(), v);
    }

    #[test]
    fn int16_worked_examples_e2_to_e7() {
        let one = |x: i64| Int16Vectors::from_i64(1, &[x]).unwrap();
        assert_eq!(rows(&one(1)), [(vec![32767], (8_388_865, -38))]);
        assert_eq!(
            one(1).digest(),
            "a6feaaef951b7fb1017c98d9508bacf279c0f9a11abce8cbd1645d3620c35359"
        );
        assert_eq!(rows(&one(-1)), [(vec![-32767], (8_388_865, -38))]);
        assert_eq!(rows(&one(0)), [(vec![0], (0, 0))]);
        assert_eq!(
            one(0).bytes(),
            unhex("696e743136203120312020202020200a00000000000000000000")
        );
        assert_eq!(
            one(0).digest(),
            "9d6d4232f654b98bf70eec7765b50be97a0b576a387ec42620316c47680f99dc"
        );
        assert_eq!(rows(&one(i64::MAX)), [(vec![32767], (8_388_865, 25))]);
        assert_eq!(rows(&one(i64::MIN)), [(vec![-32767], (8_388_865, 25))]);
        assert_eq!(
            one(i64::MIN).digest(),
            "c51a9467f316d3cd294edae892d0bb01325d8d26eeac4f1fe88e615875cb902c"
        );
        // E3: no vectors.
        let none = Int16Vectors::from_i64(3, &[]).unwrap();
        assert_eq!((none.len(), none.dim(), none.is_empty()), (0, 3, true));
        assert_eq!(none.bytes(), unhex("696e743136203020332020202020200a"));
        assert_eq!(
            none.digest(),
            "33be01ec13b5ccb8f73b5c5e7542e8e4656e931bb9119c9684418dbb784bed19"
        );
        assert!(outside(none.row(0)).contains("there is no vector 0: there are 0"));
        // E4: the ends of f64.
        let max = Int16Vectors::from_f64(2, &[f64::MAX, -f64::MAX]).unwrap();
        assert_eq!(rows(&max), [(vec![32767, -32767], (8_388_865, 986))]);
        assert_eq!(
            max.digest(),
            "3ce1d27864383e538925d72cf6327ebdfa53084b4c6e95bca9d2dcea0c366c77"
        );
        assert_eq!(
            overflow(max.similarity(0, &max, 0)),
            "the similarity of int16 vectors"
        );
        let tiny = Int16Vectors::from_f64(2, &[5e-324, 0.0]).unwrap();
        assert_eq!(rows(&tiny), [(vec![32767, 0], (8_388_865, -1112))]);
        assert_eq!(
            tiny.digest(),
            "f5d946274d930f0d3741ed0c8aa5b2267945da0d4c279d086080bd688bd37425"
        );
        let tenths = Int16Vectors::from_f64(3, &[0.1, 0.2, -0.3]).unwrap();
        assert_eq!(
            rows(&tenths),
            [(vec![10922, 21845, -32767], (10_066_637, -40))]
        );
        assert_eq!(
            tenths.digest(),
            "d9adf64e2713b8618ad9a9830d531375a970003a087b0999d80315bcbd361bdf"
        );
        let tenths8 = Int8Vectors::from_f64(3, &[0.1, 0.2, -0.3]).unwrap();
        assert_eq!(tenths8.row(0).unwrap(), &[42, 85, -127]);
        // E5: each half goes to the even neighbour.
        let ties = Int16Vectors::from_f64(4, &[32767.0, 0.5, 1.5, -2.5]).unwrap();
        assert_eq!(rows(&ties), [(vec![32767, 0, 2, -2], (SCALE_MIN, -23))]);
        assert_eq!(
            ties.digest(),
            "a44e265a993ee975d1298c6094a9d0a7e0e3e1ffcb51b502ccf0ae9f28e28804"
        );
        // E6: 16 bits separate what 8 bits merge.
        let v = Int16Vectors::from_i64(2, &[1000, 3, 1000, 5, 1000, 4]).unwrap();
        let s = (16_384_501, -29);
        assert_eq!(
            rows(&v),
            [
                (vec![32767, 98], s),
                (vec![32767, 164], s),
                (vec![32767, 131], s)
            ]
        );
        assert_eq!(v.cosine(0, &v, 2, 62).unwrap(), 4_611_683_679_732_658_453);
        assert_eq!(v.cosine(1, &v, 2, 62).unwrap(), 4_611_683_679_770_323_164);
        assert_eq!(
            v.digest(),
            "0bd888cd4129aa6d04568601821594a2e7cc1cf267d90f12245ffbb9cf3233b9"
        );
        let w = Int8Vectors::from_i64(2, &[1000, 3, 1000, 5, 1000, 4]).unwrap();
        assert_eq!(w.codes(), &[127, 0, 127, 1, 127, 1]);
        assert_eq!(w.cosine(0, &w, 2, 62).unwrap(), 4_611_543_062_522_320_086);
        assert_eq!(w.cosine(1, &w, 2, 62).unwrap(), 1 << 62);
        // E7.
        let big = Int16Vectors::from_i64(3, &[i64::MAX, i64::MIN, 1]).unwrap();
        assert_eq!(rows(&big), [(vec![32767, -32767, 0], (8_388_865, 25))]);
        assert_eq!(
            big.digest(),
            "ebb021b4874a43e7990bdde2515193f785819a8dcb3221d83959292ad119cbf1"
        );
    }

    #[test]
    fn int16_worked_example_e8_a_header_with_no_space() {
        if cfg!(debug_assertions) {
            return;
        }
        let v = Int16Vectors::from_i64(12_345, &vec![0; 1_234_500]).unwrap();
        let bytes = v.bytes();
        assert_eq!(&bytes[..16], b"int16 100 12345\n");
        assert_eq!(bytes.len(), 2_469_816);
        assert!(bytes[16..].iter().all(|&b| b == 0));
        assert_eq!(
            v.digest(),
            "2e045fa3e4699d83a25b6b158497295bbf9402ed3fb647f5905e08213c63186e"
        );
        assert_eq!(Int16Vectors::read(&bytes).unwrap(), v);
    }

    /// I1, I2 and I3 of one vector, stated directly in exact numbers.
    fn holds_the_scale_laws(values: &[f64], v: &Int16Vectors, r: usize) {
        let (m, e) = v.scale(r).unwrap();
        let row = v.row(r).unwrap();
        let peak = values.iter().map(|x| exact(x.abs())).max().unwrap();
        if peak == Rational::ZERO {
            assert_eq!((m, e), (0, 0));
            assert!(row.iter().all(|&q| q == 0));
            return;
        }
        assert!((SCALE_MIN..2 * SCALE_MIN).contains(&m));
        let s = scale_value(m, e);
        let top = Rational::integer(32767);
        assert!(s.checked_mul(&top).unwrap() >= peak);
        let below = if m == SCALE_MIN {
            scale_value(2 * SCALE_MIN - 1, e - 1)
        } else {
            scale_value(m - 1, e)
        };
        assert!(below.checked_mul(&top).unwrap() < peak);
        assert_eq!(row.iter().map(|q| q.unsigned_abs()).max(), Some(32767));
        let half = Rational::new(1, 2).unwrap();
        for (x, &q) in values.iter().zip(row) {
            assert_ne!(q, i16::MIN);
            let off = exact(*x)
                .checked_div(&s)
                .unwrap()
                .checked_sub(&Rational::integer(q.into()))
                .unwrap()
                .checked_abs()
                .unwrap();
            assert!(off <= half, "{x} coded {q} at {m}·2^{e}");
            if off == half {
                assert_eq!(q % 2, 0);
            }
            // I3: |2 (x - q s)| <= s.
            let err = exact(*x)
                .checked_sub(&Rational::integer(q.into()).checked_mul(&s).unwrap())
                .unwrap()
                .checked_abs()
                .unwrap();
            assert!(err.checked_mul(&Rational::integer(2)).unwrap() <= s);
        }
    }

    /// I8 for one vector read both ways: `32767·s16·2^23 ≤ 127·s8·(2^23 + 1)` in whole numbers.
    fn finer_than_int8(s16: (u32, i32), s8: (u32, i32)) {
        let left = 32767 * u128::from(s16.0);
        let right = 127 * u128::from(s8.0) * ((1 << 23) + 1);
        let k = i64::from(s16.1) + 23 - i64::from(s8.1);
        if k >= 0 {
            assert!(left << k <= right, "{s16:?} {s8:?}");
        } else {
            assert!(left <= right << -k, "{s16:?} {s8:?}");
        }
    }

    /// I4 and I9 for vector 0 of `a` and of `b`, the values read being `x` and `y`.
    fn within_the_bound_and_below_int8s(x: &[f64], y: &[f64]) {
        let d = x.len();
        let (a, b) = (
            Int16Vectors::from_f64(d, x).unwrap(),
            Int16Vectors::from_f64(d, y).unwrap(),
        );
        let (a8, b8) = (
            Int8Vectors::from_f64(d, x).unwrap(),
            Int8Vectors::from_f64(d, y).unwrap(),
        );
        let dot = x
            .iter()
            .zip(y)
            .map(|(p, q)| exact(*p).checked_mul(&exact(*q)).unwrap())
            .fold(Rational::ZERO, |s, t| s.checked_add(&t).unwrap());
        let sim = a.similarity(0, &b, 0).unwrap();
        let bound = a.bound(0, &b, 0).unwrap();
        let (sa, sb) = (a.scale(0).unwrap(), b.scale(0).unwrap());
        let code_dot = Rational::integer(a.code_dot(0, &b, 0).unwrap().into());
        assert_eq!(
            sim,
            scale_value(sa.0, sa.1)
                .checked_mul(&scale_value(sb.0, sb.1))
                .unwrap()
                .checked_mul(&code_dot)
                .unwrap()
        );
        assert!(dot.checked_sub(&sim).unwrap().checked_abs().unwrap() <= bound);
        assert!(bound <= a8.bound(0, &b8, 0).unwrap());
    }

    #[test]
    fn int16_scale_codes_and_errors_hold_on_every_small_vector() {
        let ten = [-3.0, -1.0, 0.0, 1.0, 2.0, 5.0, 0.5, -0.75, 32767.0, 32767.5];
        let mut vectors: Vec<Vec<f64>> = Vec::new();
        for d in 1..=3u32 {
            for n in 0..10usize.pow(d) {
                let values: Vec<f64> = (0..d).map(|k| ten[n / 10usize.pow(k) % 10]).collect();
                vectors.push(values);
            }
        }
        assert_eq!(vectors.len(), 1_110);
        for values in &vectors {
            let v = Int16Vectors::from_f64(values.len(), values).unwrap();
            holds_the_scale_laws(values, &v, 0);
            if values.iter().any(|&x| x != 0.0) {
                let w = Int8Vectors::from_f64(values.len(), values).unwrap();
                finer_than_int8(v.scale(0).unwrap(), w.scale(0).unwrap());
            }
        }
        let mut pairs = 0;
        for x in vectors.iter().filter(|v| v.len() <= 2) {
            for y in vectors.iter().filter(|v| v.len() == x.len()) {
                within_the_bound_and_below_int8s(x, y);
                pairs += 1;
            }
        }
        assert_eq!(pairs, 10_100);
    }

    #[test]
    fn int16_laws_hold_on_seeded_vectors() {
        let mut seed = Seed(72).stream("vector");
        let n = if cfg!(debug_assertions) {
            1_000
        } else {
            20_000
        };
        let draw = |seed: &mut Stream| -> f64 {
            match seed.next_u64() % 3 {
                0 => (seed.next_u64() % 2001) as f64 - 1000.0,
                1 => {
                    ((seed.next_u64() >> 11) as f64 / (1u64 << 53) as f64 - 0.5)
                        * 2f64.powi((seed.next_u64() % 41) as i32 - 20)
                }
                _ => ((seed.next_u64() % (1 << 21)) as i64 - (1 << 20)) as f64 / f64::from(1 << 20),
            }
        };
        for _ in 0..n {
            let d = 1 + (seed.next_u64() % 6) as usize;
            let x: Vec<f64> = (0..d).map(|_| draw(&mut seed)).collect();
            let v = Int16Vectors::from_f64(d, &x).unwrap();
            holds_the_scale_laws(&x, &v, 0);
            if x.iter().any(|&t| t != 0.0) {
                let w = Int8Vectors::from_f64(d, &x).unwrap();
                finer_than_int8(v.scale(0).unwrap(), w.scale(0).unwrap());
            }
            // Pairs of whole numbers and of multiples of 2^-20, so the exact dot product is a
            // Rational.
            let plain = |seed: &mut Stream| -> f64 {
                match seed.next_u64() % 2 {
                    0 => (seed.next_u64() % 2001) as f64 - 1000.0,
                    _ => {
                        ((seed.next_u64() % (1 << 21)) as i64 - (1 << 20)) as f64
                            / f64::from(1 << 20)
                    }
                }
            };
            let x: Vec<f64> = (0..d).map(|_| plain(&mut seed)).collect();
            let y: Vec<f64> = (0..d).map(|_| plain(&mut seed)).collect();
            within_the_bound_and_below_int8s(&x, &y);
        }
        // Whole numbers over all of i64: I8 on every vector that is not all zeros.
        for _ in 0..n {
            let d = 1 + (seed.next_u64() % 6) as usize;
            let x: Vec<i64> = (0..d).map(|_| seed.next_u64() as i64).collect();
            let (v, w) = (
                Int16Vectors::from_i64(d, &x).unwrap(),
                Int8Vectors::from_i64(d, &x).unwrap(),
            );
            if x.iter().any(|&t| t != 0) {
                finer_than_int8(v.scale(0).unwrap(), w.scale(0).unwrap());
            }
            assert_eq!(
                v.row(0).unwrap().iter().map(|q| q.unsigned_abs()).max(),
                Some(32767)
            );
        }
    }

    #[test]
    fn int16_cosines_sparse_rows_and_powers_of_two() {
        let mut seed = Seed(73).stream("vector");
        for _ in 0..200 {
            let dim = 1 + (seed.next_u64() % 20) as usize;
            let count = (seed.next_u64() % 8) as usize;
            let values: Vec<i64> = (0..dim * count)
                .map(|_| match seed.next_u64() % 3 {
                    0 => 0,
                    _ => (seed.next_u64() % 200_001) as i64 - 100_000,
                })
                .collect();
            let other = Int16Vectors::from_i64(dim, &values).unwrap();
            let one: Vec<i64> = (0..dim).map(|k| k as i64 - 3).collect();
            let v = Int16Vectors::from_i64(dim, &one).unwrap();
            if v.row(0).unwrap().iter().all(|&q| q == 0) {
                continue;
            }
            for f in [0, 16, COS_FRAC_BITS] {
                let got = v.cosines(0, &other, f).unwrap();
                let want: Vec<Option<i128>> = (0..other.len())
                    .map(|j| v.cosine(0, &other, j, f).ok())
                    .collect();
                assert_eq!(got, want);
            }
            // I6: sparse rows are the vectors written out in full.
            let sparse: Vec<Vec<(u64, i64)>> = values
                .chunks(dim)
                .map(|r| {
                    r.iter()
                        .enumerate()
                        .filter(|(k, x)| **x != 0 || k % 2 == 0)
                        .map(|(k, &x)| (k as u64, x))
                        .collect()
                })
                .collect();
            let from_sparse = Int16Vectors::from_sparse(dim, &sparse).unwrap();
            assert_eq!(from_sparse, other);
            assert_eq!(from_sparse.digest(), other.digest());
            let floats: Vec<f64> = values.iter().map(|&x| x as f64).collect();
            assert_eq!(Int16Vectors::from_f64(dim, &floats).unwrap(), other);
            // I5: times 2^k, e moves by k and nothing else; zeros keep (0, 0).
            for k in [1i32, 7, -3] {
                let scaled: Vec<f64> = floats.iter().map(|x| x * 2f64.powi(k)).collect();
                let w = Int16Vectors::from_f64(dim, &scaled).unwrap();
                assert_eq!(w.codes(), other.codes());
                for r in 0..other.len() {
                    let (m, e) = other.scale(r).unwrap();
                    let want = if m == 0 { (0, 0) } else { (m, e + k) };
                    assert_eq!(w.scale(r).unwrap(), want);
                }
            }
        }
        // Whole numbers below 2^53 read as floats and as integers give one value.
        let ints = [(1i64 << 53) - 1, -(1 << 52), 12_345];
        let floats: Vec<f64> = ints.iter().map(|&n| n as f64).collect();
        assert_eq!(
            Int16Vectors::from_i64(3, &ints).unwrap(),
            Int16Vectors::from_f64(3, &floats).unwrap()
        );
        let v = Int16Vectors::from_i64(2, &[3, 4, 0, 0]).unwrap();
        assert_eq!(v.cosines(0, &v, 16).unwrap(), [Some(65_536), None]);
        assert!(v
            .cosines(0, &Int16Vectors::from_i64(2, &[]).unwrap(), 16)
            .unwrap()
            .is_empty());
        // The hashing trick's counts go in as they come out.
        let counts =
            crate::ground::lex::hashed_counts(&["the", "cat", "sat", "on", "the"], 16, true)
                .unwrap();
        let mut dense = vec![0_i64; 16];
        for &(i, c) in &counts {
            dense[i as usize] = c;
        }
        assert_eq!(
            Int16Vectors::from_sparse(16, &[counts]).unwrap(),
            Int16Vectors::from_i64(16, &dense).unwrap()
        );
        assert_eq!(
            Int16Vectors::from_sparse(3, &[vec![], vec![(1, 0)]]).unwrap(),
            Int16Vectors::from_i64(3, &[0; 6]).unwrap()
        );
        // A scale that rounds up to 2^24 moves to the next exponent.
        let up = Int16Vectors::from_i64(1, &[32767 * (1 << 24) - 1]).unwrap();
        assert_eq!(rows(&up), [(vec![32767], (SCALE_MIN, 1))]);
    }

    #[test]
    fn int16_bytes_read_back_and_every_fault_is_refused() {
        let v = Int16Vectors::from_i64(2, &[3, 4, 6, 8]).unwrap();
        let bytes = v.bytes();
        assert_eq!(Int16Vectors::read(&bytes).unwrap().bytes(), bytes);
        let with = |at: usize, new: &[u8]| {
            let mut b = bytes.clone();
            b[at..at + new.len()].copy_from_slice(new);
            b
        };
        let refused = |b: &[u8]| outside(Int16Vectors::read(b));
        // A code of -32768; no code of 32767 in either vector.
        assert!(refused(&with(38, &[0x00, 0x80])).contains("a code of -32768"));
        assert!(refused(&with(34, &[0xfe, 0x7f])).contains("no code of ±32767"));
        let both = {
            let mut b = with(34, &[0xfe, 0x7f]);
            b[38..40].copy_from_slice(&[0xfe, 0x7f]);
            b
        };
        assert!(refused(&both).contains("vector 0"));
        assert!(refused(&bytes[..39]).contains("39 bytes where the header says 40"));
        // m at and past its ends; a vector of zeros with a scale.
        assert!(refused(&with(16, &(SCALE_MIN - 1).to_le_bytes())).contains("mantissa"));
        assert!(refused(&with(16, &(2 * SCALE_MIN).to_le_bytes())).contains("mantissa"));
        let mut top = with(16, &(2 * SCALE_MIN - 1).to_le_bytes());
        assert_eq!(
            Int16Vectors::read(&top).unwrap().scale(0).unwrap().0,
            2 * SCALE_MIN - 1
        );
        top[32..36].copy_from_slice(&[0, 0, 0, 0]);
        assert!(refused(&top).contains("vector 0"));
        let zero = Int16Vectors::from_i64(1, &[0]).unwrap().bytes();
        let mut scaled = zero.clone();
        scaled[20] = 1;
        assert!(refused(&scaled).contains("a vector of zeros with the scale (0, 1)"));
        // Headers not as written.
        for head in [
            &b"int8 0 3       \n"[..],
            b"Int16 0 3      \n",
            b"int16 00 3     \n",
            b"int16 0 03     \n",
            b"int16 +0 3     \n",
            b"int16\t0 3      \n",
            b"int16  0 3     \n",
            b"int16 0 3\n",
            b"int16 0 3        \n",
            b"int16 0 0      \n",
            b"int16 0 -3     \n",
            b"int16 0\n",
            b"",
            b"int16 0 3       ",
        ] {
            assert!(Int16Vectors::read(head).is_err(), "{head:?}");
            refused(head);
        }
        assert_eq!(
            Int16Vectors::read(b"int16 0 3      \n").unwrap(),
            Int16Vectors::from_i64(3, &[]).unwrap()
        );
        // A header whose vectors could not fit in memory, or whose number passes usize.
        for (len, dim) in [
            (usize::MAX, usize::MAX),
            (usize::MAX / 2, 2),
            (1, usize::MAX / 2 + 1),
        ] {
            assert!(refused(header("int16", len, dim).as_bytes()).contains("do not fit in memory"));
        }
        assert!(refused(b"int16 99999999999999999999999 1\n").contains("is not `int16"));
        // Every single byte of E1 changed in turn: refused, or read as exactly those bytes.
        let mut read = 0;
        for at in 0..bytes.len() {
            for change in [1u8, 0x80, 0xff] {
                let mut b = bytes.clone();
                b[at] ^= change;
                if let Ok(w) = Int16Vectors::read(&b) {
                    assert_eq!(w.bytes(), b);
                    read += 1;
                }
            }
        }
        assert!(read > 0);
        // Scales whose exponents no f64 or i64 gives are read; their similarities are given
        // where the two exponents add to a small number and refused where they do not.
        let mut hi = Int16Vectors::from_i64(1, &[1]).unwrap().bytes();
        hi[16..24].copy_from_slice(&[0, 0, 0x80, 0, 0xff, 0xff, 0xff, 0x7f]);
        let mut lo = hi.clone();
        lo[20..24].copy_from_slice(&i32::MIN.to_le_bytes());
        let (hi, lo) = (
            Int16Vectors::read(&hi).unwrap(),
            Int16Vectors::read(&lo).unwrap(),
        );
        assert_eq!(hi.scale(0).unwrap(), (SCALE_MIN, i32::MAX));
        assert_eq!(hi.cosine(0, &lo, 0, 8).unwrap(), 256);
        overflow(hi.similarity(0, &hi, 0));
        overflow(lo.bound(0, &lo, 0));
        let half = Rational::new(
            i128::from(SCALE_MIN) * i128::from(SCALE_MIN) * 32767 * 32767,
            2,
        )
        .unwrap();
        assert_eq!(hi.similarity(0, &lo, 0).unwrap(), half);
        hi.bound(0, &lo, 0).unwrap();
    }

    #[test]
    fn int16_refusals_each_by_name_and_in_order() {
        assert!(outside(Int16Vectors::from_i64(0, &[])).contains("at least one dimension"));
        assert!(outside(Int16Vectors::from_f64(0, &[f64::NAN])).contains("at least one dimension"));
        assert!(outside(Int16Vectors::from_sparse(0, &[vec![(5, 1)]]))
            .contains("at least one dimension"));
        assert_eq!(
            outside(Int16Vectors::from_i64(2, &[1, 2, 3])),
            "3 values cannot be cut into vectors of dimension 2"
        );
        assert_eq!(
            outside(Int16Vectors::from_i64(2, &[1])),
            "1 value cannot be cut into vectors of dimension 2"
        );
        // The shape is refused before a value that is not finite.
        assert!(outside(Int16Vectors::from_f64(2, &[f64::NAN])).contains("1 value"));
        for x in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(outside(Int16Vectors::from_f64(1, &[x])).contains("not finite"));
        }
        assert!(outside(Int16Vectors::from_sparse(2, &[vec![(2, 1)]]))
            .contains("not below the dimension 2"));
        assert!(
            outside(Int16Vectors::from_sparse(2, &[vec![(1, 1), (1, 1)]]))
                .contains("does not come after 1")
        );
        assert!(
            outside(Int16Vectors::from_sparse(2, &[vec![(u64::MAX, 1)]])).contains("not below")
        );
        assert_eq!(
            overflow(Int16Vectors::from_sparse(usize::MAX, &[vec![], vec![]])),
            "int16 vectors"
        );
        assert_eq!(
            overflow(Int16Vectors::from_sparse(usize::MAX, &[vec![]])),
            "int16 vectors"
        );
        assert_eq!(
            overflow(Int16Vectors::from_sparse(usize::MAX / 2 + 1, &[vec![]])),
            "int16 vectors"
        );
        let v = Int16Vectors::from_i64(2, &[1, 2, 0, 0]).unwrap();
        let w = Int16Vectors::from_i64(3, &[1, 2, 3]).unwrap();
        let one = Int16Vectors::from_i64(2, &[1, 2]).unwrap();
        assert_eq!(outside(v.row(2)), "there is no vector 2: there are 2");
        assert_eq!(outside(one.row(1)), "there is no vector 1: there is 1");
        outside(v.scale(2));
        for r in [
            v.code_dot(0, &w, 0).map(|_| ()),
            v.cosine(0, &w, 0, 8).map(|_| ()),
            v.cosines(0, &w, 8).map(|_| ()),
            v.similarity(0, &w, 0).map(|_| ()),
            v.bound(0, &w, 0).map(|_| ()),
        ] {
            assert!(outside(r).contains("dimension 2 and one of dimension 3"));
        }
        outside(v.code_dot(2, &v, 0));
        outside(v.code_dot(0, &v, 2));
        outside(v.similarity(0, &v, 2));
        outside(v.bound(2, &v, 0));
        outside(v.cosines(2, &v, 8));
        // Zeros at i, then at j, then the places; 62 is given.
        assert!(outside(v.cosine(1, &v, 0, 8)).contains("squared norms"));
        assert!(outside(v.cosine(0, &v, 1, 8)).contains("squared norms"));
        assert!(outside(v.cosine(1, &v, 0, 63)).contains("squared norms"));
        assert!(outside(v.cosine(0, &v, 0, 63)).contains("63 binary places"));
        assert_eq!(v.cosine(0, &v, 0, 62).unwrap(), 1 << 62);
        assert!(outside(v.cosines(1, &v, 63)).contains("all zeros"));
        assert!(outside(v.cosines(0, &v, 63)).contains("63 binary places"));
        // A dot product of codes that leaves i64 is refused by code_dot alone.
        assert_eq!(narrow(i128::from(i64::MAX)).unwrap(), i64::MAX);
        assert_eq!(narrow(i128::from(i64::MIN)).unwrap(), i64::MIN);
        assert_eq!(overflow(narrow(i128::from(i64::MAX) + 1)), "int16 vectors");
        assert_eq!(overflow(narrow(i128::from(i64::MIN) - 1)), "int16 vectors");
        // A similarity that is not a ratio of two i128.
        let big = Int16Vectors::from_i64(2, &[i64::MAX, i64::MAX]).unwrap();
        assert_eq!(
            overflow(big.similarity(0, &big, 0)),
            "the similarity of int16 vectors"
        );
        let small = Int16Vectors::from_f64(1, &[32767.0 * 2f64.powi(-52)]).unwrap();
        assert_eq!(small.scale(0).unwrap(), (SCALE_MIN, -75));
        assert_eq!(
            small.similarity(0, &small, 0).unwrap(),
            Rational::new(32767 * 32767, 1 << 104).unwrap()
        );
    }

    #[test]
    fn int8_vectors_give_the_bytes_they_gave_before() {
        // Digests of the released library, before the helpers were shared with int16.
        for (values, digest) in [
            (
                &[3i64, 4, 6, 8][..],
                "b561dbc31e826bf21c87f04a3b006b8c247c1d9b46c5c453f23f780f72d121d5",
            ),
            (
                &[1000, 3, 1000, 5, 1000, 4],
                "48b8e4f14bb8f8b7ae921ada17d134d673997f129b35a46447461213e3c08d05",
            ),
        ] {
            assert_eq!(Int8Vectors::from_i64(2, values).unwrap().digest(), digest);
        }
        let cases: [(usize, &[f64], &str); 5] = [
            (
                1,
                &[1.0],
                "f9c639df5500298b83ac72ef34c9846ea858ddd6e1b00ab30910408eac679c18",
            ),
            (
                3,
                &[0.1, 0.2, -0.3],
                "a6be3d164d41e824f8df2b90f0634b3a64dd3ec58da272ca12b5460453e5c4af",
            ),
            (
                2,
                &[f64::MAX, -f64::MAX],
                "23f79cfe004b95960a7302a80846adfd0a33978cb7c12a755da8a3ab8eca0400",
            ),
            (
                2,
                &[5e-324, 0.0],
                "82348963340b7966f0f2f25850f29ee7e58d8f8346b50df7bcc3b048d9684dbf",
            ),
            (
                4,
                &[127.0, 2.5, 3.5, -2.5],
                "77aace6fd31f7cca8cb2024ecb002bc404f35909b62394ef88f2045ca6c1569f",
            ),
        ];
        for (dim, values, digest) in cases {
            assert_eq!(Int8Vectors::from_f64(dim, values).unwrap().digest(), digest);
        }
        assert_eq!(
            Int8Vectors::from_i64(3, &[i64::MAX, i64::MIN, 1])
                .unwrap()
                .digest(),
            "f6699b87873473d0fa9f7823232490fcbf7f0fee48b752e033a9942625f9b7f1"
        );
        let v = Int8Vectors::from_i64(2, &[3, 4, 6, 8]).unwrap();
        assert_eq!(
            v.similarity(0, &v, 1).unwrap().to_string(),
            "899020217343631417/18014398509481984"
        );
    }
}

#[cfg(test)]
mod space_tests {
    use super::*;

    type Row = Vec<(u64, i64)>;

    fn outside<T: std::fmt::Debug>(r: Result<T, Error>) -> String {
        match r {
            Err(Error::OutsideDomain { reason, .. }) => reason,
            other => panic!("not OutsideDomain: {other:?}"),
        }
    }

    fn overflow<T: std::fmt::Debug>(r: Result<T, Error>) -> &'static str {
        match r {
            Err(Error::Overflow { operation }) => operation,
            other => panic!("not Overflow: {other:?}"),
        }
    }

    const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    const EMPTY: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

    fn space(family: Family, width: u64, coding: Coding) -> Space {
        Space::new(None, None, family, width, coding).unwrap()
    }

    fn s2() -> Space {
        space(Family::Fnv1a64, 1024, Coding::Counts)
    }

    fn holds(sa: &Space, a: &[(u64, i64)], sb: &Space, b: &[(u64, i64)]) -> Meeting {
        let m = meet(sa, a, sb, b).unwrap();
        assert_eq!(
            verify_meeting(sa, a, sb, b, &m).unwrap(),
            Vec::<String>::new()
        );
        assert_eq!(meet(sb, b, sa, a).unwrap(), m);
        m
    }

    #[test]
    fn spaces_worked_examples_s1_to_s7() {
        let s1 = space(Family::Unhashed, 1, Coding::Counts);
        assert_eq!(
            s1.text(),
            "vec-space\nsplitter none\nrules none\nfamily none\nwidth 1\ncoding counts\n"
        );
        assert_eq!(s1.bytes().len(), 69);
        assert_eq!(
            s1.digest(),
            "d2b2f9c8fa15a44f2b1d7bbbad333cf14b1cdf2d318a4c6f3d78be58b9b8b0bd"
        );
        assert_eq!(s1.digest(), hex(&crate::ground::text::sha256(&s1.bytes())));
        let s3 = space(Family::Fnv1a64Signed, 1024, Coding::Counts);
        let s4 = Space::new(
            Some(ABC),
            Some(EMPTY),
            Family::Fnv1a64Signed,
            1024,
            Coding::Int16,
        )
        .unwrap();
        let s5 = Space::new(None, Some(ABC), Family::Unhashed, 384, Coding::Int8).unwrap();
        let s6 = space(Family::Unhashed, u64::MAX, Coding::Counts);
        let s7 = space(Family::Fnv1a64, 1024, Coding::Int8);
        for (s, len, digest) in [
            (
                &s2(),
                75,
                "4bb1a545fe93de2c03409f2340a03a74f3224bfaa336b41648a7647e11f7431c",
            ),
            (
                &s3,
                82,
                "e49c357abac55a354604ff60fd5383d2a723aa4f0ee1f5195e1aee4a1b53eef5",
            ),
            (
                &s4,
                201,
                "7dcbd274a2d929d906dd096160e0e81efe903ff55200177a6fbdb09b3d13afd7",
            ),
            (
                &s5,
                129,
                "3940f32fb3df46ef1060a3cf556c90006665576277c967ac5518bb9c86d071f4",
            ),
            (
                &s6,
                88,
                "9a24990f9daf26e8b0ba41284b1303e0b90ea385b69c26bee4fe217ef22346a7",
            ),
            (
                &s7,
                73,
                "bddab7df003a13be05232ffae1c33e19f38c3a280afea97aba8c6ad27e236a79",
            ),
        ] {
            assert_eq!((s.bytes().len(), s.digest().as_str()), (len, digest));
        }
        assert!(s6.text().contains("\nwidth 18446744073709551615\n"));
        assert_eq!((s4.splitter(), s4.rules()), (Some(ABC), Some(EMPTY)));
        assert_eq!((s5.splitter(), s5.rules()), (None, Some(ABC)));
        assert_eq!(
            (s4.family(), s4.width(), s4.coding()),
            (Family::Fnv1a64Signed, 1024, Coding::Int16)
        );
        // S1, S2: equal fields, one digest; one field changed, another.
        s2().same(&s2()).unwrap();
        s4.same(&s4.clone()).unwrap();
        let both = outside(s2().same(&s3));
        assert!(
            both.contains(&s2().digest()) && both.contains(&s3.digest()),
            "{both}"
        );
        outside(s3.same(&s2()));
        outside(s2().same(&s7));
        outside(s2().same(&space(Family::Fnv1a64, 2048, Coding::Counts)));
        let with = |splitter: Option<&str>, rules: Option<&str>| {
            Space::new(splitter, rules, Family::Fnv1a64Signed, 1024, Coding::Int16).unwrap()
        };
        outside(s4.same(&with(Some(EMPTY), Some(ABC))));
        outside(s4.same(&with(None, Some(EMPTY))));
        outside(s4.same(&with(Some(ABC), None)));
    }

    #[test]
    fn words_of_families_and_codings_and_what_a_space_refuses() {
        for f in Family::ALL {
            assert_eq!(Family::read(f.as_str()).unwrap(), f);
        }
        for c in Coding::ALL {
            assert_eq!(Coding::read(c.as_str()).unwrap(), c);
        }
        assert_eq!(
            Family::ALL.map(Family::as_str),
            ["none", "fnv1a64", "fnv1a64-signed"]
        );
        assert_eq!(Coding::ALL.map(Coding::as_str), ["counts", "int8", "int16"]);
        assert_eq!(Coding::ALL.map(Coding::top), [None, Some(127), Some(32767)]);
        for word in ["murmur", "", "None", "fnv1a64 "] {
            assert!(outside(Family::read(word)).contains("is not a family"));
        }
        for word in ["int32", "", "Int8", "count"] {
            assert!(outside(Coding::read(word)).contains("is not a coding"));
        }
        let new = |s: Option<&str>, r: Option<&str>, w: u64| {
            Space::new(s, r, Family::Unhashed, w, Coding::Counts)
        };
        let upper = ABC.to_uppercase();
        assert!(outside(new(Some(&upper), None, 1)).contains("the splitter"));
        assert!(outside(new(None, Some(&ABC[1..]), 1)).contains("the rules"));
        assert!(outside(new(None, Some(&format!("{ABC}0")), 1)).contains("the rules"));
        assert!(outside(new(Some(&upper), Some("x"), 0)).contains("the splitter"));
        assert!(outside(new(None, Some("x"), 0)).contains("the rules"));
        assert!(outside(new(None, None, 0)).contains("a width of 0"));
        new(Some(ABC), Some(ABC), u64::MAX).unwrap();
    }

    #[test]
    fn counts_are_the_hashed_counts_the_space_declares() {
        let s3 = space(Family::Fnv1a64Signed, 1024, Coding::Counts);
        let first = ["to", "be", "or", "not", "to", "be"];
        let second = ["that", "is", "the", "question"];
        assert_eq!(s2().counts(&first).unwrap(), [(164, 3), (320, 2), (842, 1)]);
        assert_eq!(
            s2().counts(&second).unwrap(),
            [(380, 1), (469, 1), (709, 1), (780, 1)]
        );
        assert_eq!(s2().counts(&["to", "be"]).unwrap(), [(164, 1), (320, 1)]);
        assert_eq!(
            s3.counts(&second).unwrap(),
            [(380, 1), (469, 1), (709, -1), (780, 1)]
        );
        assert_eq!(s3.counts(&first).unwrap(), s2().counts(&first).unwrap());
        // Whatever the coding, the counts come before it.
        assert_eq!(
            space(Family::Fnv1a64, 1024, Coding::Int16)
                .counts(&first)
                .unwrap(),
            s2().counts(&first).unwrap()
        );
        assert!(s2().counts::<&str>(&[]).unwrap().is_empty());
        for w in [1, 2, 7, u64::MAX] {
            let s = space(Family::Fnv1a64Signed, w, Coding::Counts);
            assert_eq!(
                s.counts(&second).unwrap(),
                crate::ground::lex::hashed_counts(&second, w, true).unwrap()
            );
            assert!(s.counts(&second).unwrap().iter().all(|&(slot, _)| slot < w));
        }
        assert!(
            outside(space(Family::Unhashed, 1, Coding::Counts).counts(&first))
                .contains("the family none")
        );
    }

    #[test]
    fn a_space_holds_vectors_of_its_coding_and_width() {
        let s7 = space(Family::Fnv1a64, 2, Coding::Int8);
        let s16 = space(Family::Fnv1a64, 2, Coding::Int16);
        let (v8, v16) = (
            Int8Vectors::from_i64(2, &[1, 2]).unwrap(),
            Int16Vectors::from_i64(2, &[1, 2]).unwrap(),
        );
        s7.holds_int8(&v8).unwrap();
        s16.holds_int16(&v16).unwrap();
        s7.holds_int8(&Int8Vectors::from_i64(2, &[]).unwrap())
            .unwrap();
        s16.holds_int16(&Int16Vectors::from_i64(2, &[]).unwrap())
            .unwrap();
        assert!(outside(s7.holds_int16(&v16)).contains("coding is int8"));
        assert!(outside(s16.holds_int8(&v8)).contains("coding is int16"));
        assert!(
            outside(space(Family::Fnv1a64, 2, Coding::Counts).holds_int8(&v8)).contains("counts")
        );
        let v3 = Int8Vectors::from_i64(3, &[1, 2, 3]).unwrap();
        assert!(outside(s7.holds_int8(&v3)).contains("dimension 3 in a space of width 2"));
        // The coding is refused before the width.
        assert!(outside(s16.holds_int8(&v3)).contains("coding"));
        let s1024 = space(Family::Fnv1a64, 1024, Coding::Int8);
        outside(s1024.holds_int8(&v8));
    }

    #[test]
    fn meetings_worked_examples_m1_to_m7() {
        let s = s2();
        let d = s.digest();
        let (c1, c2, c3) = (
            s.counts(&["to", "be", "or", "not", "to", "be"]).unwrap(),
            s.counts(&["that", "is", "the", "question"]).unwrap(),
            s.counts(&["to", "be"]).unwrap(),
        );
        let m1 = holds(&s, &c1, &s, &c2);
        assert_eq!(
            (m1.shared(), m1.first(), m1.dot(), m1.is_disjoint()),
            (0, None, None, true)
        );
        assert_eq!(m1.space(), d);
        assert_eq!(
            m1.text(),
            format!("vec-meeting\nspace {d}\nverdict disjoint\nshared 0\nfirst none\ndot none\n")
        );
        assert_eq!(m1.bytes().len(), 129);
        assert_eq!(
            m1.digest(),
            "39138856352fddb8bd7c4ca84ded865fabd491a89edaa3c3366239e7f9194f6e"
        );
        assert_eq!(m1, Meeting::new(&d, 0, None, None).unwrap());
        let m2 = holds(&s, &c1, &s, &c3);
        assert_eq!(
            (m2.shared(), m2.first(), m2.dot(), m2.is_disjoint()),
            (2, Some(164), Some(5), false)
        );
        assert_eq!(
            (m2.bytes().len(), m2.digest().as_str()),
            (
                123,
                "555c7f7d1409e152ec56bd21580f811bb1db2ff8cdc1b07c9da58b2d6cf268c1"
            )
        );
        assert!(m2
            .text()
            .contains("\nverdict scored\nshared 2\nfirst 164\ndot 5\n"));
        // M3, M4, M6: empty rows, and listed zeros, are disjoint.
        assert_eq!(holds(&s, &[], &s, &[]), m1);
        assert_eq!(holds(&s, &[], &s, &c1), m1);
        assert_eq!(holds(&s, &[(3, 0), (5, 2)], &s, &[(3, 7), (5, 0)]), m1);
        // M5: a scored zero.
        let m5 = holds(&s, &[(3, 1), (5, 1)], &s, &[(3, 1), (5, -1)]);
        assert_eq!(
            (m5.shared(), m5.first(), m5.dot(), m5.is_disjoint()),
            (2, Some(3), Some(0), false)
        );
        assert_eq!(
            (m5.bytes().len(), m5.digest().as_str()),
            (
                121,
                "97aa2733cfa154fa76f59af8cb5bf55403d2ed560a50b526eeaf7e75a7aab285"
            )
        );
        // M7: i64::MIN with itself.
        let m7 = holds(&s, &[(0, i64::MIN)], &s, &[(0, i64::MIN)]);
        assert_eq!(m7.dot(), Some(1 << 126));
        assert_eq!(
            m7.digest(),
            "2828721aab118d0b9d5d40718065a61d20465b3d52593ce42683ff3b79e19edd"
        );
        // The zero this names: today's path scores the disjoint pair 0, as it scores M5's.
        let rows = [c1.clone(), c2.clone()];
        assert_eq!(
            Int8Vectors::from_sparse(1024, &rows)
                .unwrap()
                .code_dot(0, &Int8Vectors::from_sparse(1024, &rows).unwrap(), 1)
                .unwrap(),
            0
        );
        let v16 = Int16Vectors::from_sparse(1024, &rows).unwrap();
        assert_eq!(v16.code_dot(0, &v16, 1).unwrap(), 0);
        assert_eq!(v16.cosine(0, &v16, 1, 62).unwrap(), 0);
    }

    #[test]
    fn meetings_at_the_ends_of_i128_and_of_the_width() {
        let s = s2();
        let (min, max) = (i64::MIN, i64::MAX);
        // M8: one past i128::MAX.
        let two_min = [(0, min), (1, min)];
        assert_eq!(
            overflow(meet(&s, &two_min, &s, &two_min)),
            "a meeting of two vectors"
        );
        // M9, M10.
        let m9 = holds(&s, &two_min, &s, &[(0, max), (1, max)]);
        assert_eq!(
            m9.dot(),
            Some(-170_141_183_460_469_231_713_240_559_642_174_554_112)
        );
        assert_eq!(
            m9.digest(),
            "5fcc751e79ba5c2b73b79dc5d8e87949fbdc2a11193215c93095edb002eb5ba6"
        );
        let m10 = holds(&s, &[(0, max), (1, max)], &s, &[(0, max), (1, max)]);
        assert_eq!(
            m10.dot(),
            Some(170_141_183_460_469_231_694_793_815_568_465_002_498)
        );
        assert_eq!(
            m10.digest(),
            "ec0f2e02f3ac3f3eb26daa47bb46de39005c4f229b45157fa3ba99cf48ef2dcd"
        );
        // M13: the sum passes i128 on the way and comes back, to i128::MAX.
        let (a13, b13) = ([(0, min), (1, min), (2, 1)], [(0, min), (1, min), (2, -1)]);
        let m13 = holds(&s, &a13, &s, &b13);
        assert_eq!(
            (m13.shared(), m13.first(), m13.dot()),
            (3, Some(0), Some(i128::MAX))
        );
        assert_eq!(
            (m13.bytes().len(), m13.digest().as_str()),
            (
                159,
                "aae6ea0c976023f53a70f34081de980c8af58c71eaf19767fabf85b571286d4f"
            )
        );
        let (a13x, b13x) = (
            [&a13[..], &[(3, 1)]].concat(),
            [&b13[..], &[(3, 1)]].concat(),
        );
        overflow(meet(&s, &a13x, &s, &b13x));
        overflow(verify_meeting(&s, &a13x, &s, &b13x, &m13));
        // M14: to i128::MIN, then one past.
        let (a14, b14) = ([(0, min), (1, min), (2, min)], [(0, max), (1, max), (2, 2)]);
        let m14 = holds(&s, &a14, &s, &b14);
        assert_eq!(m14.dot(), Some(i128::MIN));
        assert_eq!(
            (m14.bytes().len(), m14.digest().as_str()),
            (
                160,
                "e1596c5cd2f47310ca3034b35b7abe82a885492ab3536a7d15e21255fc0631a3"
            )
        );
        let (a14x, b14x) = (
            [&a14[..], &[(3, -1)]].concat(),
            [&b14[..], &[(3, 1)]].concat(),
        );
        overflow(meet(&s, &a14x, &s, &b14x));
        overflow(verify_meeting(&s, &a14x, &s, &b14x, &m14));
        overflow(verify_meeting(&s, &two_min, &s, &two_min, &m10));
        // M11: the last slot of the widest space, and a slot of u64::MAX.
        let s6 = space(Family::Unhashed, u64::MAX, Coding::Counts);
        let last = u64::MAX - 1;
        let m11 = holds(&s6, &[(last, 1)], &s6, &[(last, -1)]);
        assert_eq!(
            (m11.shared(), m11.first(), m11.dot()),
            (1, Some(last), Some(-1))
        );
        assert_eq!(
            (m11.bytes().len(), m11.digest().as_str()),
            (
                141,
                "762ad0bf2c583bf68e790f18e2955d689d5903904bfe5e554e2d31c917642f65"
            )
        );
        assert!(outside(meet(&s6, &[(u64::MAX, 1)], &s6, &[]))
            .contains("slot 18446744073709551615 is not below"));
        outside(verify_meeting(&s6, &[], &s6, &[(u64::MAX, 1)], &m11));
        // M15: codes of int8, then a value past the top.
        let s7 = space(Family::Fnv1a64, 1024, Coding::Int8);
        let m15 = holds(&s7, &[(0, 127), (5, -3)], &s7, &[(5, 2), (9, 127)]);
        assert_eq!(
            (m15.shared(), m15.first(), m15.dot()),
            (1, Some(5), Some(-6))
        );
        assert_eq!(
            (m15.bytes().len(), m15.digest().as_str()),
            (
                122,
                "e7fc727375980b5ece2696be722bcb255305ce81ad8f52feec053471be2d8765"
            )
        );
        assert!(outside(meet(&s7, &[(0, 128)], &s7, &[])).contains("passes the coding's top, 127"));
        assert!(outside(meet(&s7, &[], &s7, &[(0, -128)])).contains("row b"));
        outside(verify_meeting(&s7, &[(0, 128)], &s7, &[], &m15));
        // M16: what the constructor takes, as it knows no width.
        let d = s.digest();
        for (m, len, digest) in [
            (
                Meeting::new(&d, 1, Some(0), Some(i128::MAX)).unwrap(),
                159,
                "3001bd8ac168fa4935d046097a114576c814d4eb42d6597e5f5515646fa692ef",
            ),
            (
                Meeting::new(&d, 1, Some(0), Some(i128::MIN)).unwrap(),
                160,
                "a669b47f15a232004c9c52fc6695e60638be8991a68c6b62b0fea3f71f1c6d85",
            ),
            (
                Meeting::new(&d, u64::MAX, Some(u64::MAX), Some(0)).unwrap(),
                159,
                "cf004b0205459fbed8cdd52d444693c96894087055c5ad1dcd898be3c17c693a",
            ),
        ] {
            assert_eq!((m.bytes().len(), m.digest().as_str()), (len, digest));
            assert!(!verify_meeting(&s, &[(0, 1)], &s, &[(0, 1)], &m)
                .unwrap()
                .is_empty());
        }
    }

    #[test]
    fn meetings_refused_each_by_name_and_in_order() {
        let (s, s3) = (s2(), space(Family::Fnv1a64Signed, 1024, Coding::Counts));
        let s7 = space(Family::Fnv1a64, 1024, Coding::Int8);
        let d = s.digest();
        // Two spaces whose digests differ, first of all, whatever the rows hold.
        for (other, rows) in [(&s3, &[][..]), (&s7, &[(5000, 1), (1, 1)][..])] {
            let why = outside(meet(&s, rows, other, rows));
            assert!(why.contains(&d) && why.contains(&other.digest()), "{why}");
            let m = Meeting::new(&d, 0, None, None).unwrap();
            let why = outside(verify_meeting(&s, rows, other, rows, &m));
            assert!(why.contains(&d) && why.contains(&other.digest()), "{why}");
        }
        // Then row a, then row b, entry by entry.
        let s16 = space(Family::Fnv1a64, 1024, Coding::Int16);
        let m0 = Meeting::new(&d, 0, None, None).unwrap();
        for (sp, a, b, says) in [
            (
                &s,
                vec![(1024, 0)],
                vec![],
                "row a, entry 0: slot 1024 is not below the width 1024",
            ),
            (
                &s,
                vec![(5, 1), (3, 1)],
                vec![],
                "row a, entry 1: slot 3 does not come after 5",
            ),
            (
                &s,
                vec![(5, 1), (5, 1)],
                vec![],
                "row a, entry 1: slot 5 does not come after 5",
            ),
            (
                &s,
                vec![(1, 1)],
                vec![(2, 1), (1024, 1)],
                "row b, entry 1: slot 1024",
            ),
            (&s, vec![(2000, 1)], vec![(2000, 1)], "row a, entry 0"),
            (
                &s7,
                vec![(0, 127), (1, 128)],
                vec![],
                "row a, entry 1: the value 128 passes the coding's top, 127",
            ),
            (
                &s16,
                vec![],
                vec![(0, -32768)],
                "row b, entry 0: the value -32768 passes the coding's top, 32767",
            ),
        ] {
            let why = outside(meet(sp, &a, sp, &b));
            assert!(why.contains(says), "{why}");
            outside(verify_meeting(sp, &a, sp, &b, &m0));
        }
        holds(&s16, &[(0, -32767), (1, 32767)], &s16, &[(1, 1)]);
        holds(&s, &[(0, i64::MIN)], &s, &[(1, i64::MAX)]);
        // Meeting::new.
        let upper = d.to_uppercase();
        assert!(outside(Meeting::new(&upper, 0, None, None)).contains("not a digest"));
        assert!(outside(Meeting::new(&d[1..], 1, Some(3), Some(1))).contains("not a digest"));
        assert!(outside(Meeting::new(&d, 0, Some(3), None)).contains("no shared slot"));
        assert!(outside(Meeting::new(&d, 0, None, Some(0))).contains("no shared slot"));
        assert_eq!(
            outside(Meeting::new(&d, 1, Some(3), None)),
            "1 shared slot with no first slot or no dot product"
        );
        assert_eq!(
            outside(Meeting::new(&d, 2, None, Some(5))),
            "2 shared slots with no first slot or no dot product"
        );
        assert!(Meeting::new(&d, u64::MAX, Some(0), Some(i128::MIN)).is_ok());
    }

    #[test]
    fn every_small_pair_meets_as_its_vectors_say_and_every_false_meeting_is_told() {
        let s = space(Family::Unhashed, 3, Coding::Counts);
        let d = s.digest();
        let full: Vec<[i64; 3]> = (0..27)
            .map(|n| [n % 3 - 1, n / 3 % 3 - 1, n / 9 - 1])
            .collect();
        let dropped = |v: &[i64; 3]| -> Row {
            (0..3)
                .filter(|&k| v[k] != 0)
                .map(|k| (k as u64, v[k]))
                .collect()
        };
        let listed = |v: &[i64; 3]| -> Row { (0..3).map(|k| (k as u64, v[k])).collect() };
        let (mut disjoint, mut zeros, mut told) = (0, 0, 0);
        for x in &full {
            for y in &full {
                let both: Vec<u64> = (0..3)
                    .filter(|&k| x[k] != 0 && y[k] != 0)
                    .map(|k| k as u64)
                    .collect();
                let dot: i128 = (0..3).map(|k| i128::from(x[k] * y[k])).sum();
                let want = if both.is_empty() {
                    Meeting::new(&d, 0, None, None).unwrap()
                } else {
                    Meeting::new(&d, both.len() as u64, Some(both[0]), Some(dot)).unwrap()
                };
                for (a, b) in [
                    (dropped(x), dropped(y)),
                    (listed(x), listed(y)),
                    (dropped(x), listed(y)),
                ] {
                    assert_eq!(holds(&s, &a, &s, &b), want);
                    let c = 3 - 2 * i64::from(x[0] > 0);
                    let scaled: Row = a.iter().map(|&(k, v)| (k, c * v)).collect();
                    let m = meet(&s, &scaled, &s, &b).unwrap();
                    assert_eq!(
                        (m.shared(), m.first(), m.dot()),
                        (
                            want.shared(),
                            want.first(),
                            want.dot().map(|t| t * i128::from(c))
                        )
                    );
                }
                disjoint += usize::from(both.is_empty());
                zeros += usize::from(!both.is_empty() && dot == 0);
                let (a, b) = (dropped(x), dropped(y));
                for shared in 0..=3u64 {
                    let firsts: Vec<Option<u64>> = if shared == 0 {
                        vec![None]
                    } else {
                        (0..3).map(Some).collect()
                    };
                    for first in firsts {
                        let dots: Vec<Option<i128>> = if shared == 0 {
                            vec![None]
                        } else {
                            (-3..=3).map(Some).collect()
                        };
                        for dot in dots {
                            let m = Meeting::new(&d, shared, first, dot).unwrap();
                            if m != want {
                                assert!(!verify_meeting(&s, &a, &s, &b, &m).unwrap().is_empty());
                                told += 1;
                            }
                        }
                    }
                }
            }
        }
        assert_eq!((disjoint, zeros, told), (125, 120, 45_927));
    }

    #[test]
    fn forged_meetings_are_each_refused_and_true_ones_pass() {
        let s = s2();
        let a: Row = vec![(164, 3), (320, 2), (842, 1)];
        let b: Row = vec![(164, 1), (320, 1)];
        let c: Row = vec![(380, 1), (469, 1), (709, 1), (780, 1)];
        let m2 = holds(&s, &a, &s, &b);
        let changed = |d: &str| {
            let mut t = d.to_string();
            let last = if t.ends_with('0') { "1" } else { "0" };
            t.replace_range(63.., last);
            t
        };
        let d = s.digest();
        let forged = |shared, first, dot| Meeting::new(&d, shared, first, dot).unwrap();
        for m in [
            Meeting::new(&changed(&d), 2, Some(164), Some(5)).unwrap(),
            forged(3, Some(164), Some(5)),
            forged(1, Some(164), Some(5)),
            forged(2, Some(320), Some(5)),
            forged(2, Some(842), Some(5)),
            forged(2, Some(0), Some(5)),
            forged(2, Some(164), Some(6)),
            forged(2, Some(164), Some(4)),
            forged(2, Some(164), Some(-5)),
            forged(0, None, None),
        ] {
            assert!(
                !verify_meeting(&s, &a, &s, &b, &m).unwrap().is_empty(),
                "{m:?}"
            );
        }
        let m1 = holds(&s, &a, &s, &c);
        for m in [
            Meeting::new(&changed(&d), 0, None, None).unwrap(),
            forged(1, Some(164), Some(0)),
        ] {
            assert!(
                !verify_meeting(&s, &a, &s, &c, &m).unwrap().is_empty(),
                "{m:?}"
            );
        }
        // A row changed under a fixed value.
        for (a2, b2) in [
            (a.clone(), vec![(164, 1), (320, 1), (842, 1)]),
            (a.clone(), vec![(164, 1)]),
            (a.clone(), vec![(164, 0), (320, 1)]),
            (vec![(164, 3), (842, 1)], b.clone()),
        ] {
            assert!(!verify_meeting(&s, &a2, &s, &b2, &m2).unwrap().is_empty());
        }
        assert!(!verify_meeting(&s, &a, &s, &b, &m1).unwrap().is_empty());
        // Controls: the rows exchanged, a listed zero, a second space of the same fields.
        assert!(verify_meeting(&s, &b, &s, &a, &m2).unwrap().is_empty());
        let zeroed: Row = vec![(164, 3), (320, 2), (500, 0), (842, 1)];
        assert!(verify_meeting(&s, &zeroed, &s, &b, &m2).unwrap().is_empty());
        let again = Space::new(None, None, Family::Fnv1a64, 1024, Coding::Counts).unwrap();
        assert!(verify_meeting(&s, &a, &again, &b, &m2).unwrap().is_empty());
    }

    /// The source of `verify_meeting`, from its signature to the line that closes it, whichever
    /// way the lines end.
    fn checker_source(source: &str) -> &str {
        let start = source.find("pub fn verify_meeting(").unwrap();
        let close = if source.contains("\r\n") {
            "\r\n}"
        } else {
            "\n}"
        };
        let end = start + source[start..].find(close).unwrap() + close.len();
        &source[start..end]
    }

    #[test]
    fn the_checker_is_short_and_written_apart_from_the_method() {
        let source = include_str!("vec.rs");
        for text in [source.to_string(), source.replace('\n', "\r\n")] {
            let checker = checker_source(&text);
            assert!(
                checker.lines().count() <= 80,
                "{} lines",
                checker.lines().count()
            );
            for call in [
                "meet(",
                ".text()",
                ".bytes()",
                ".digest()",
                ".same(",
                "differ(",
                "in_place(",
                ".top()",
            ] {
                assert!(!checker.contains(call), "the checker calls {call}");
            }
            assert!(checker.contains("binary_search"));
        }
    }
}
