//! `vec`: vectors as int8 codes, each vector with one dyadic scale.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - VEC-INT8 int8 codes of vectors, with an exact similarity and a certified bound: [`Int8Vectors`], [`SCALE_MIN`], implemented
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
/// `2^23 ≤ m < 2^24` and `127·m·2^e ≥ peak`.
fn scale_of(peak: (u128, i32)) -> (u32, i32) {
    let (a, k) = peak;
    // a/127 lies in [2^56.01, 2^57.01), so floor(log2(a/127)) is 56 or 57.
    let n: i32 = if a >= 127 << 57 { 57 } else { 56 };
    let d: u128 = 127 << (n - 23);
    let m = a.div_ceil(d);
    let e = n + k - 23;
    if m == 1 << 24 {
        (SCALE_MIN, e + 1)
    } else {
        (m as u32, e)
    }
}

/// The code of `x` at the scale `(m, e)`, `m > 0`, where `|x| ≤ 127·m·2^e`.
fn code_of(x: Dyadic, m: u32, e: i32) -> i8 {
    if x.a == 0 {
        return 0;
    }
    let m = u128::from(m);
    let t = i64::from(x.k) - i64::from(e);
    let q = if t >= 0 {
        // |x| ≤ 127·m·2^e, so a·2^t ≤ 127·m < 2^31 and t ≤ 31.
        round_half_even(x.a << t.min(64) as u32, m)
    } else if t <= -42 {
        // a ≤ 2^63 and m ≥ 2^23, so a / (m·2^−t) ≤ 2^−2: below a half.
        0
    } else {
        round_half_even(x.a, m << (-t) as u32)
    };
    let q = q.min(127) as i8;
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
                    let (m, e) = scale_of(peak);
                    codes.extend(row.map(|x| code_of(x, m, e)));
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
            let (m, e) = scale_of(peak);
            for &(i, v) in row {
                // Checked above: every index is below dim, so it is a usize.
                codes[start + i as usize] = code_of(Dyadic::of_i64(v), m, e);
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
        dyadic(m, i64::from(ea) + i64::from(eb))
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
        dyadic(m, i64::from(ea) + i64::from(eb) - 2)
    }

    /// The bytes: a text line `int8 <len> <dim>`, padded with spaces so that the line and its
    /// line feed fill a multiple of 8 bytes; then each vector's scale, `m` as a `u32` and `e` as
    /// an `i32`, little-endian; then the codes, row-major, a byte each.
    pub fn bytes(&self) -> Vec<u8> {
        let head = header(self.len(), self.dim);
        let mut out = Vec::with_capacity(head.len() + 8 * self.len() + self.codes.len());
        self.write(&mut |b| out.extend_from_slice(b));
        out
    }

    /// The bytes, a piece at a time, so a digest hashes them as they are written.
    fn write(&self, put: &mut impl FnMut(&[u8])) {
        put(header(self.len(), self.dim).as_bytes());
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
        let lf = bytes
            .iter()
            .position(|&b| b == b'\n')
            .ok_or_else(|| refuse(OP_READ, "there is no header line"))?;
        let head = std::str::from_utf8(&bytes[..lf])
            .map_err(|_| refuse(OP_READ, "the header is not text"))?;
        let unread = || {
            refuse(
                OP_READ,
                format!("the header {head:?} is not `int8 <len> <dim>`"),
            )
        };
        let words: Vec<&str> = head.trim_end_matches(' ').split(' ').collect();
        let [word, len, dim] = words[..] else {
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
        if word != "int8" || dim == 0 {
            return Err(unread());
        }
        let written = header(len, dim);
        if !bytes.starts_with(written.as_bytes()) {
            return Err(unread());
        }
        let start = written.len();
        let need = len
            .checked_mul(dim)
            .and_then(|c| len.checked_mul(8).and_then(|s| s.checked_add(c)))
            .and_then(|b| b.checked_add(start))
            .ok_or_else(|| refuse(OP_READ, "the header's vectors do not fit in memory"))?;
        if bytes.len() != need {
            return Err(refuse(
                OP_READ,
                format!("{} bytes where the header says {need}", bytes.len()),
            ));
        }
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

/// The header line of `len` vectors of dimension `dim`, padded with spaces so that the line
/// and its line feed fill a multiple of 8 bytes.
fn header(len: usize, dim: usize) -> String {
    let mut head = format!("int8 {len} {dim}");
    while (head.len() + 1) % 8 != 0 {
        head.push(' ');
    }
    head.push('\n');
    head
}

/// `m·2^e` as a ratio of two `i128`, or `Overflow`.
fn dyadic(m: i128, e: i64) -> Result<Rational, Error> {
    let too_big = || Error::Overflow {
        operation: OP_SIMILARITY,
    };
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::seed::{Seed, Stream};

    fn exact(x: f64) -> Rational {
        Rational::from_f64(x).unwrap()
    }

    /// `m·2^e` exactly, for the scales these tests draw (|e| ≤ 100).
    fn scale_value(m: u32, e: i32) -> Rational {
        dyadic(i128::from(m), i64::from(e)).unwrap()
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
            matches!(Int8Vectors::read(header(len, dim).as_bytes()),
                Err(Error::OutsideDomain { reason, .. }) if reason.contains("do not fit in memory"))
        };
        assert!(too_many(usize::MAX, usize::MAX));
        assert!(too_many(usize::MAX / 2 + 1, 2));
    }
}
