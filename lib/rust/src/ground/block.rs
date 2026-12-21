//! `block`: stacked exact numbers in one canonical array.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - BLOCK-VALUE stacked exact numbers in one canonical array: [`Block`], [`Kind`], implemented
//!
//! A block holds many exact numbers at once: a shape, row-major, and the numbers in
//! common-denominator form, a whole numerator for each place over one denominator for the whole
//! block. It is how values cross into and out of fastwsp without a value at a time: a list of
//! points, a batch of outputs. The numerators are `i32` or `i64` side by side, so a caller reads
//! them in place, as a typed array in JavaScript or through numpy in Python.
//!
//! **Canonical, so equal values give equal bytes.** The denominator is the least one: no whole
//! number above 1 divides it and every numerator, and a block of zeros has denominator 1. The
//! kind is the narrowest that holds every numerator. Every constructor gives that form, and
//! [`Block::read`] refuses bytes in any other.

use crate::error::amount;
use crate::ground::num::{euclid, Rational};
use crate::ground::text::{hex, Sha256};
use crate::Error;

const OP: &str = "a block";
const OP_READ: &str = "a block read from bytes";

/// The integer type of a block's numerators. More may come, so a match needs an arm for the
/// rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// 32-bit, little-endian: four bytes a number.
    I32,
    /// 64-bit, little-endian: eight bytes a number.
    I64,
}

impl Kind {
    /// Its name in a block's bytes: `i32` or `i64`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::I32 => "i32",
            Self::I64 => "i64",
        }
    }

    /// The kind with this name.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "i32" => Some(Self::I32),
            "i64" => Some(Self::I64),
            _ => None,
        }
    }

    /// Bytes a number.
    pub const fn width(self) -> usize {
        match self {
            Self::I32 => 4,
            Self::I64 => 8,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Numerators {
    I32(Vec<i32>),
    I64(Vec<i64>),
}

impl Numerators {
    fn len(&self) -> usize {
        match self {
            Self::I32(v) => v.len(),
            Self::I64(v) => v.len(),
        }
    }

    fn at(&self, i: usize) -> i64 {
        match self {
            Self::I32(v) => i64::from(v[i]),
            Self::I64(v) => v[i],
        }
    }
}

/// Exact numbers stacked in one array: a shape, row-major, and a whole numerator for each place
/// over one positive denominator (BLOCK-VALUE). Always in its canonical form (see the module).
///
/// # Example
///
/// ```
/// use fastwsp::ground::block::Block;
/// use fastwsp::ground::num::Rational;
///
/// let (half, quarter) = (Rational::new(1, 2)?, Rational::new(1, 4)?);
/// let block = Block::from_rationals(&[2], &[half, quarter])?;
/// assert_eq!(block.shape(), [2]);
/// assert_eq!(block.values(), [half, quarter]);
/// assert_eq!(block.value(1), quarter);
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Block {
    shape: Vec<usize>,
    numerators: Numerators,
    denominator: i64,
}

fn refuse(operation: &'static str, reason: impl Into<String>) -> Error {
    Error::OutsideDomain {
        operation,
        reason: reason.into(),
    }
}

/// The number of places of a shape. Refused when it has no dimension, and with `Overflow` when
/// its dimensions other than 0 multiply past `usize`, wherever a 0 stands: so the product of any
/// of a block's dimensions fits.
fn places(shape: &[usize], operation: &'static str) -> Result<usize, Error> {
    if shape.is_empty() {
        return Err(refuse(operation, "a block has at least one dimension"));
    }
    let product = shape
        .iter()
        .filter(|&&d| d != 0)
        .try_fold(1usize, |n, &d| n.checked_mul(d))
        .ok_or(Error::Overflow { operation })?;
    Ok(if shape.contains(&0) { 0 } else { product })
}

fn written(shape: &[usize]) -> String {
    shape
        .iter()
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join("x")
}

impl Block {
    /// A block of `i32` numerators over `denominator`, row-major in `shape`. Refused with
    /// `OutsideDomain`: a shape with no dimension or whose places are not the numerators, and a
    /// denominator that is not positive.
    pub fn from_i32(
        shape: &[usize],
        numerators: Vec<i32>,
        denominator: i64,
    ) -> Result<Self, Error> {
        let mut v = numerators;
        Self::check(shape, v.len(), denominator)?;
        let g = v.iter().fold(denominator.unsigned_abs(), |g, &n| {
            euclid(g, u64::from(n.unsigned_abs()))
        });
        // g divides the denominator, so it fits i64, and a quotient by it is no larger than the
        // numerator.
        let g = i64::try_from(g).expect("g divides the denominator");
        if g > 1 {
            for n in &mut v {
                *n = i32::try_from(i64::from(*n) / g).expect("no larger than the numerator");
            }
        }
        let denominator = denominator / g;
        Ok(Self {
            shape: shape.to_vec(),
            numerators: Numerators::I32(v),
            denominator,
        })
    }

    /// A block of `i64` numerators over `denominator`, row-major in `shape`; held as `i32` when
    /// every reduced numerator fits. Refused as [`Block::from_i32`] refuses.
    pub fn from_i64(
        shape: &[usize],
        numerators: Vec<i64>,
        denominator: i64,
    ) -> Result<Self, Error> {
        let mut v = numerators;
        Self::check(shape, v.len(), denominator)?;
        let g = v.iter().fold(denominator.unsigned_abs(), |g, &n| {
            euclid(g, n.unsigned_abs())
        });
        let g = i64::try_from(g).expect("g divides the denominator");
        if g > 1 {
            for n in &mut v {
                *n /= g;
            }
        }
        let denominator = denominator / g;
        let numerators = if v.iter().all(|&n| i32::try_from(n).is_ok()) {
            Numerators::I32(
                v.into_iter()
                    .map(|n| i32::try_from(n).expect("checked above"))
                    .collect(),
            )
        } else {
            Numerators::I64(v)
        };
        Ok(Self {
            shape: shape.to_vec(),
            numerators,
            denominator,
        })
    }

    /// The exact numbers `values`, row-major in `shape`, over their least common denominator.
    /// Refused with `Overflow` when that denominator or a numerator over it leaves `i64`, and as
    /// [`Block::from_i32`] refuses.
    pub fn from_rationals(shape: &[usize], values: &[Rational]) -> Result<Self, Error> {
        let overflow = || Error::Overflow { operation: OP };
        let mut den: i128 = 1;
        for v in values {
            let d = v.denominator();
            let g = i128::try_from(euclid(den.unsigned_abs(), d.unsigned_abs()))
                .map_err(|_| overflow())?;
            den = (den / g).checked_mul(d).ok_or_else(overflow)?;
            if i64::try_from(den).is_err() {
                return Err(overflow());
            }
        }
        let numerators = values
            .iter()
            .map(|v| {
                v.numerator()
                    .checked_mul(den / v.denominator())
                    .and_then(|n| i64::try_from(n).ok())
                    .ok_or_else(overflow)
            })
            .collect::<Result<Vec<_>, _>>()?;
        Self::from_i64(
            shape,
            numerators,
            i64::try_from(den).map_err(|_| overflow())?,
        )
    }

    fn check(shape: &[usize], len: usize, denominator: i64) -> Result<(), Error> {
        let n = places(shape, OP)?;
        if n != len {
            return Err(refuse(
                OP,
                format!(
                    "the shape {} has {} and there are {}",
                    written(shape),
                    amount(n, "place"),
                    amount(len, "numerator")
                ),
            ));
        }
        if denominator < 1 {
            return Err(refuse(
                OP,
                format!("the denominator is {denominator}; it is positive"),
            ));
        }
        Ok(())
    }

    /// The shape, row-major: the first dimension varies slowest.
    pub fn shape(&self) -> &[usize] {
        &self.shape
    }

    /// The numerators' kind.
    pub const fn kind(&self) -> Kind {
        match self.numerators {
            Numerators::I32(_) => Kind::I32,
            Numerators::I64(_) => Kind::I64,
        }
    }

    /// The one denominator, at least 1.
    pub const fn denominator(&self) -> i64 {
        self.denominator
    }

    /// The number of places.
    pub fn len(&self) -> usize {
        self.numerators.len()
    }

    /// True when a dimension is 0.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The number at place `i`, counted row-major. Panics past the end, as a slice does.
    pub fn value(&self, i: usize) -> Rational {
        Rational::new(
            i128::from(self.numerators.at(i)),
            i128::from(self.denominator),
        )
        .expect("a positive denominator")
    }

    /// Every number, row-major.
    pub fn values(&self) -> Vec<Rational> {
        (0..self.len()).map(|i| self.value(i)).collect()
    }

    /// The rows: the first dimension's entries, each the numbers of the other dimensions,
    /// row-major. A one-dimensional block has one number a row.
    pub fn rows(&self) -> impl Iterator<Item = Vec<Rational>> + '_ {
        // The shape's dimensions other than 0 multiply within usize (see `places`), so this does.
        let width = self.shape[1..].iter().product::<usize>();
        (0..self.shape[0]).map(move |r| {
            (r * width..(r + 1) * width)
                .map(|i| self.value(i))
                .collect()
        })
    }

    /// The numerators, when they are `i32`.
    pub fn as_i32(&self) -> Option<&[i32]> {
        match &self.numerators {
            Numerators::I32(v) => Some(v),
            Numerators::I64(_) => None,
        }
    }

    /// The numerators, when they are `i64`.
    pub fn as_i64(&self) -> Option<&[i64]> {
        match &self.numerators {
            Numerators::I64(v) => Some(v),
            Numerators::I32(_) => None,
        }
    }

    /// The numbers of a one-dimensional block as indexes: whole and at least 0, and each below
    /// `bound` when there is one. Refused with `OutsideDomain`, naming the place, otherwise;
    /// `what` names them.
    pub fn indexes(&self, bound: Option<usize>, what: &str) -> Result<Vec<usize>, Error> {
        if self.shape.len() != 1 {
            return Err(refuse(
                OP,
                format!(
                    "the {what} list is a block of shape {}; it takes one dimension",
                    written(&self.shape)
                ),
            ));
        }
        let range = match bound {
            Some(b) => format!("a whole number from 0 to {}", b.saturating_sub(1)),
            None => "a whole number from 0".to_string(),
        };
        (0..self.len())
            .map(|i| {
                let v = self.value(i);
                v.is_integer()
                    .then(|| usize::try_from(v.numerator()).ok())
                    .flatten()
                    .filter(|&k| bound.is_none_or(|b| k < b))
                    .ok_or_else(|| refuse(OP, format!("{what} {i} is {v}; it is {range}")))
            })
            .collect()
    }

    /// The rows of `self`, a block of shape `[n, width]`, beside the indexes of `labels`, a block
    /// of shape `[n]` (see [`Block::indexes`]): the points of a block, as the folds take them.
    pub(crate) fn points(
        &self,
        labels: &Block,
        bound: Option<usize>,
        what: &str,
    ) -> Result<(impl Iterator<Item = Vec<Rational>> + '_, Vec<usize>), Error> {
        let ys = labels.indexes(bound, what)?;
        if self.shape.len() != 2 || self.shape[0] != ys.len() {
            return Err(refuse(
                OP,
                format!(
                    "the points are a block of shape {} and the {what} list one of shape {}; they take [n, inputs] and [n]",
                    written(&self.shape),
                    written(&labels.shape)
                ),
            ));
        }
        Ok((self.rows(), ys))
    }

    /// The bytes: a text line `block <kind> <shape> <denominator>`, the shape its dimensions
    /// joined by `x`, padded with spaces so that the line and its line feed fill a multiple of 8
    /// bytes; then the numerators, little-endian, which so begin on an 8-byte boundary.
    pub fn bytes(&self) -> Vec<u8> {
        let head = self.head();
        let mut out = Vec::with_capacity(head.len() + self.len() * self.kind().width());
        self.write(&head, &mut |b| out.extend_from_slice(b));
        out
    }

    /// The header line, padded so that it and its line feed fill a multiple of 8 bytes.
    fn head(&self) -> String {
        let mut head = format!(
            "block {} {} {}",
            self.kind().name(),
            written(&self.shape),
            self.denominator
        );
        while (head.len() + 1) % 8 != 0 {
            head.push(' ');
        }
        head.push('\n');
        head
    }

    /// The bytes after `head`, a piece at a time, so a digest hashes them as they are written.
    fn write(&self, head: &str, put: &mut impl FnMut(&[u8])) {
        put(head.as_bytes());
        let mut buffer = [0u8; 4096];
        let mut filled = 0;
        let mut push = |b: &[u8], put: &mut dyn FnMut(&[u8])| {
            if filled + b.len() > buffer.len() {
                put(&buffer[..filled]);
                filled = 0;
            }
            buffer[filled..filled + b.len()].copy_from_slice(b);
            filled += b.len();
        };
        match &self.numerators {
            Numerators::I32(v) => v.iter().for_each(|n| push(&n.to_le_bytes(), put)),
            Numerators::I64(v) => v.iter().for_each(|n| push(&n.to_le_bytes(), put)),
        }
        put(&buffer[..filled]);
    }

    /// The SHA-256 of the bytes, in lowercase hex.
    pub fn digest(&self) -> String {
        let mut hasher = Sha256::new();
        self.write(&self.head(), &mut |b| hasher.update(b));
        hex(&hasher.finish())
    }

    /// The block whose bytes these are. Refused with `OutsideDomain`: a header that is not
    /// exactly as [`Block::bytes`] writes it, numerators that are not the shape's places, and a
    /// block not in its canonical form.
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
                format!("the header {head:?} is not `block <kind> <shape> <denominator>`"),
            )
        };
        let text = head.trim_end_matches(' ');
        let parts: Vec<&str> = text.split(' ').collect();
        let [word, kind, shape, den] = parts[..] else {
            return Err(unread());
        };
        let whole = |s: &str| {
            s.bytes().all(|b| b.is_ascii_digit())
                && !s.is_empty()
                && (s == "0" || !s.starts_with('0'))
        };
        if word != "block" || !whole(den) || !shape.split('x').all(whole) {
            return Err(unread());
        }
        let kind = Kind::from_name(kind).ok_or_else(unread)?;
        let shape: Vec<usize> = shape
            .split('x')
            .map(str::parse)
            .collect::<Result<_, _>>()
            .map_err(|_| unread())?;
        let den: i64 = den.parse().map_err(|_| unread())?;
        let mut padded = text.len() + 1;
        while padded % 8 != 0 {
            padded += 1;
        }
        if lf + 1 != padded {
            return Err(refuse(
                OP_READ,
                "the header is not padded to a multiple of 8 bytes",
            ));
        }
        let n = places(&shape, OP_READ)?;
        let data = &bytes[padded..];
        let want = n
            .checked_mul(kind.width())
            .ok_or(Error::Overflow { operation: OP_READ })?;
        if data.len() != want {
            return Err(refuse(
                OP_READ,
                format!(
                    "the shape {} of {} takes {} and {} follow the header",
                    written(&shape),
                    kind.name(),
                    amount(want, "byte"),
                    amount(data.len(), "byte")
                ),
            ));
        }
        let block = match kind {
            Kind::I32 => Self::from_i32(
                &shape,
                data.as_chunks::<4>()
                    .0
                    .iter()
                    .map(|&c| i32::from_le_bytes(c))
                    .collect(),
                den,
            ),
            Kind::I64 => Self::from_i64(
                &shape,
                data.as_chunks::<8>()
                    .0
                    .iter()
                    .map(|&c| i64::from_le_bytes(c))
                    .collect(),
                den,
            ),
        }
        .map_err(|e| match e {
            Error::OutsideDomain { reason, .. } => refuse(OP_READ, reason),
            other => other,
        })?;
        if block.bytes() != bytes {
            return Err(refuse(
                OP_READ,
                "the block is not in its canonical form: the least denominator and the narrowest kind",
            ));
        }
        Ok(block)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(n: i128, d: i128) -> Rational {
        Rational::new(n, d).unwrap()
    }

    #[test]
    fn the_digest_is_the_sha256_of_the_bytes_at_every_size() {
        for n in [0_usize, 1, 1023, 1024, 1025, 3000] {
            let small =
                Block::from_i32(&[n], (0..n as i32).map(|i| i * 7 - 50).collect(), 1).unwrap();
            let wide =
                Block::from_i64(&[n], (0..n as i64).map(|i| (i << 33) - 9).collect(), 7).unwrap();
            for b in [small, wide] {
                assert_eq!(b.digest(), hex(&crate::ground::text::sha256(&b.bytes())));
            }
        }
    }

    #[test]
    fn a_block_is_held_in_its_canonical_form() {
        // 2/6, 4/6, 0/6 is 1/3, 2/3, 0 over 3.
        let b = Block::from_i32(&[3], vec![2, 4, 0], 6).unwrap();
        assert_eq!((b.as_i32().unwrap(), b.denominator()), (&[1, 2, 0][..], 3));
        assert_eq!(b.values(), [q(1, 3), q(2, 3), q(0, 1)]);
        // Zeros take denominator 1; i64 numerators that fit are held as i32.
        assert_eq!(
            Block::from_i64(&[2], vec![0, 0], 9).unwrap().denominator(),
            1
        );
        let narrow = Block::from_i64(&[2], vec![-5, 7], 1).unwrap();
        assert_eq!(narrow.kind(), Kind::I32);
        assert_eq!(narrow, Block::from_i32(&[2], vec![-5, 7], 1).unwrap());
        let wide = Block::from_i64(&[2], vec![1 << 40, 1], 1).unwrap();
        assert_eq!(
            (wide.kind(), wide.as_i64().unwrap()),
            (Kind::I64, &[1 << 40, 1][..])
        );
        // Equal values, equal bytes, however they were given.
        let a = Block::from_rationals(&[2, 2], &[q(1, 2), q(1, 3), q(-1, 6), q(2, 1)]).unwrap();
        let b = Block::from_i64(&[2, 2], vec![6, 4, -2, 24], 12).unwrap();
        assert_eq!(
            (a.as_i32().unwrap(), a.denominator()),
            (&[3, 2, -1, 12][..], 6)
        );
        assert_eq!(a.bytes(), b.bytes());
        assert_eq!(a.digest(), b.digest());
        // The extremes reduce without overflow.
        let low = Block::from_i32(&[2], vec![i32::MIN, 0], 1 << 31).unwrap();
        assert_eq!(
            (low.as_i32().unwrap(), low.denominator()),
            (&[-1, 0][..], 1)
        );
        let low = Block::from_i64(&[1], vec![i64::MIN], 1).unwrap();
        assert_eq!(low.value(0), Rational::integer(i128::from(i64::MIN)));
    }

    #[test]
    fn rows_run_over_the_first_dimension() {
        let b = Block::from_i32(&[3, 2], vec![1, 2, 3, 4, 5, 6], 1).unwrap();
        assert_eq!((b.shape(), b.len()), (&[3, 2][..], 6));
        let rows: Vec<Vec<Rational>> = b.rows().collect();
        assert_eq!(rows[2], [q(5, 1), q(6, 1)]);
        assert_eq!(rows.len(), 3);
        let empty = Block::from_i32(&[0, 3], vec![], 1).unwrap();
        assert!(empty.is_empty());
        assert_eq!(empty.rows().count(), 0);
        let one = Block::from_i32(&[2], vec![7, 8], 1).unwrap();
        assert_eq!(
            one.rows().collect::<Vec<_>>(),
            [vec![q(7, 1)], vec![q(8, 1)]]
        );
        assert_eq!(one.indexes(Some(9), "class").unwrap(), [7, 8]);
        assert_eq!(one.indexes(None, "class").unwrap(), [7, 8]);
    }

    #[test]
    fn a_block_refuses_what_it_cannot_hold() {
        let refused = |r: Result<Block, Error>| r.unwrap_err().to_string();
        assert!(refused(Block::from_i32(&[], vec![], 1)).contains("at least one dimension"));
        assert!(refused(Block::from_i32(&[2, 2], vec![1, 2, 3], 1))
            .contains("the shape 2x2 has 4 places and there are 3 numerators"));
        assert!(refused(Block::from_i32(&[1], vec![1], 0)).contains("the denominator is 0"));
        assert!(refused(Block::from_i32(&[1], vec![1], -2)).contains("the denominator is -2"));
        assert_eq!(
            Block::from_i32(&[usize::MAX, 2], vec![], 1)
                .unwrap_err()
                .name(),
            "Overflow"
        );
        let big = Rational::integer(i128::from(i64::MAX) + 1);
        assert_eq!(
            Block::from_rationals(&[1], &[big]).unwrap_err().name(),
            "Overflow"
        );
        let small = q(1, i128::from(i64::MAX) + 1);
        assert_eq!(
            Block::from_rationals(&[1], &[small]).unwrap_err().name(),
            "Overflow"
        );
        let classes = Block::from_i32(&[3], vec![0, 2, 3], 1).unwrap();
        assert!(classes
            .indexes(Some(3), "class")
            .unwrap_err()
            .to_string()
            .contains("class 2 is 3; it is a whole number from 0 to 2"));
        let halves = Block::from_i32(&[1], vec![1], 2).unwrap();
        assert!(halves.indexes(None, "class").is_err());
        // The place refused is the one that is not whole, whatever the block's denominator.
        let mixed = Block::from_rationals(&[3], &[q(3, 1), q(0, 1), q(1, 2)]).unwrap();
        assert!(mixed
            .indexes(Some(4), "class")
            .unwrap_err()
            .to_string()
            .contains("class 2 is 1/2; it is a whole number from 0 to 3"));
        // A shape whose dimensions other than 0 multiply past usize is refused wherever its 0
        // stands, so a block's rows never multiply past it.
        for shape in [[0, usize::MAX, 2], [usize::MAX, 2, 0]] {
            assert_eq!(
                Block::from_i32(&shape, vec![], 1).unwrap_err().name(),
                "Overflow"
            );
        }
        let flat = Block::from_i32(&[2, 0, 3], vec![], 1).unwrap();
        assert_eq!(flat.rows().collect::<Vec<_>>(), [vec![], vec![]]);
        let square = Block::from_i32(&[1, 1], vec![1], 1).unwrap();
        assert!(square.indexes(None, "class").is_err());
    }

    #[test]
    fn the_bytes_are_a_padded_header_then_the_numerators() {
        let b = Block::from_i32(&[2, 3], vec![1, -2, 3, 4, 5, 6], 7).unwrap();
        let bytes = b.bytes();
        assert_eq!(&bytes[..16], b"block i32 2x3 7\n");
        assert_eq!(bytes.len(), 16 + 6 * 4);
        assert_eq!(&bytes[20..24], &(-2i32).to_le_bytes());
        assert_eq!(Block::read(&bytes).unwrap(), b);
        let w = Block::from_i64(&[1], vec![1 << 40], 1).unwrap();
        let bytes = w.bytes();
        assert_eq!(&bytes[..16], b"block i64 1 1  \n");
        assert_eq!(Block::read(&bytes).unwrap(), w);
        assert_eq!(
            Block::read(&Block::from_i32(&[0], vec![], 1).unwrap().bytes())
                .unwrap()
                .len(),
            0
        );
    }

    #[test]
    fn read_refuses_bytes_it_would_not_write() {
        let good = Block::from_i32(&[2], vec![1, 2], 3).unwrap().bytes();
        let refused = |bytes: &[u8]| Block::read(bytes).unwrap_err().to_string();
        assert!(refused(b"block i32 2 3").contains("no header line"));
        assert!(refused(b"blob i32 2 3   \n\0\0\0\0\0\0\0\0").contains("is not `block"));
        assert!(refused(b"block i16 2 3   \n\0\0\0\0").contains("is not `block"));
        assert!(refused(b"block i32 02 3  \n\0\0\0\0\0\0\0\0").contains("is not `block"));
        assert!(refused(b"block i32 2 3\n\0\0\0\0\0\0\0\0").contains("padded"));
        assert!(refused(&good[..good.len() - 1]).contains("takes 8 bytes and 7 bytes follow"));
        // 2/4 and 4/4 are not in the least denominator; a narrow value held wide is not canonical.
        let mut loose = b"block i32 2 4  \n".to_vec();
        loose.extend_from_slice(&2i32.to_le_bytes());
        loose.extend_from_slice(&4i32.to_le_bytes());
        assert!(refused(&loose).contains("canonical"));
        let mut wide = b"block i64 1 1  \n".to_vec();
        wide.extend_from_slice(&5i64.to_le_bytes());
        assert!(refused(&wide).contains("canonical"));
        assert!(refused(b"block i32 2 0  \n\0\0\0\0\0\0\0\0").contains("the denominator is 0"));
        assert_eq!(
            Block::read(&good).unwrap().digest(),
            Block::read(&good).unwrap().digest()
        );
    }
}
