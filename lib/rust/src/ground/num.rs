//! `num`: exact rationals; outward-rounded intervals; float mode with an error bound.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - NUM-RATIONAL exact rationals: [`Rational`], implemented
//! - NUM-INTERVAL outward-rounded intervals: `num::Interval`, planned
//! - NUM-FLOAT float mode with an error bound: `num::float_error`, planned
//!
//! [`Float`] is the number type of float mode: an `f64` whose tanh is computed in the crate, so
//! that every platform gets the same bits. Its error bound is NUM-FLOAT's, still planned.
//!
//! A [`Rational`] is a numerator and a positive denominator, both `i128`, always reduced. Every
//! operation is checked: one that would overflow is refused with [`Error::Overflow`], never
//! wrapped, and one outside its domain, such as a division by zero, with
//! [`Error::OutsideDomain`].

use crate::Error;
use std::cmp::Ordering;
use std::fmt;
use std::str::FromStr;

/// The numbers a network can be evaluated in.
pub trait Scalar: Clone + PartialOrd {
    /// The additive identity.
    fn zero() -> Self;
    /// The multiplicative identity.
    fn one() -> Self;
    /// `self + o`, or a refusal.
    fn add(&self, o: &Self) -> Result<Self, Error>;
    /// `self × o`, or a refusal.
    fn mul(&self, o: &Self) -> Result<Self, Error>;
    /// `max(0, self)`.
    fn relu(&self) -> Self;
    /// `tanh(self)`, or a refusal where it has no exact value.
    fn tanh(&self) -> Result<Self, Error>;
}

/// An exact rational number: `numerator / denominator`, reduced, with a positive denominator.
///
/// Two rationals are equal exactly when their reduced forms are, so equality, hashing and
/// ordering are exact.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rational {
    num: i128,
    den: i128,
}

fn gcd(a: i128, b: i128) -> u128 {
    let (mut a, mut b) = (a.unsigned_abs(), b.unsigned_abs());
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

fn overflow(operation: &'static str) -> Error {
    Error::Overflow { operation }
}

impl Rational {
    /// Zero.
    pub const ZERO: Self = Self { num: 0, den: 1 };
    /// One.
    pub const ONE: Self = Self { num: 1, den: 1 };

    /// `numerator / denominator`, reduced. A zero denominator is refused.
    pub fn new(numerator: i128, denominator: i128) -> Result<Self, Error> {
        if denominator == 0 {
            return Err(Error::OutsideDomain {
                operation: "a rational",
                reason: "the denominator is zero".into(),
            });
        }
        if numerator == 0 {
            return Ok(Self::ZERO);
        }
        let g = gcd(numerator, denominator);
        // g divides both, and g ≥ 1; it exceeds i128::MAX only when both are i128::MIN.
        let g = i128::try_from(g).map_err(|_| overflow("reducing a rational"))?;
        let (mut num, mut den) = (numerator / g, denominator / g);
        if den < 0 {
            num = num.checked_neg().ok_or(overflow("reducing a rational"))?;
            den = den.checked_neg().ok_or(overflow("reducing a rational"))?;
        }
        Ok(Self { num, den })
    }

    /// The integer `n`.
    pub const fn integer(n: i128) -> Self {
        Self { num: n, den: 1 }
    }

    /// The numerator of the reduced form; it carries the sign.
    pub const fn numerator(&self) -> i128 {
        self.num
    }

    /// The denominator of the reduced form; always positive.
    pub const fn denominator(&self) -> i128 {
        self.den
    }

    /// Whether this is a whole number.
    pub const fn is_integer(&self) -> bool {
        self.den == 1
    }

    /// `self + o`.
    pub fn checked_add(&self, o: &Self) -> Result<Self, Error> {
        let op = "rational addition";
        let g = gcd(self.den, o.den) as i128; // both positive, so g ≤ min of them
        let (b, d) = (self.den / g, o.den / g);
        let num = self
            .num
            .checked_mul(d)
            .and_then(|x| o.num.checked_mul(b).and_then(|y| x.checked_add(y)))
            .ok_or(overflow(op))?;
        let den = self.den.checked_mul(d).ok_or(overflow(op))?;
        Self::new(num, den)
    }

    /// `−self`.
    pub fn checked_neg(&self) -> Result<Self, Error> {
        Ok(Self {
            num: self
                .num
                .checked_neg()
                .ok_or(overflow("rational negation"))?,
            den: self.den,
        })
    }

    /// `self − o`.
    pub fn checked_sub(&self, o: &Self) -> Result<Self, Error> {
        self.checked_add(&o.checked_neg()?)
    }

    /// `self × o`.
    pub fn checked_mul(&self, o: &Self) -> Result<Self, Error> {
        let op = "rational multiplication";
        let g1 = gcd(self.num, o.den) as i128;
        let g2 = gcd(o.num, self.den) as i128;
        // gcd(0, d) = d for the positive d, so a zero factor still divides cleanly.
        let (g1, g2) = (g1.max(1), g2.max(1));
        let num = (self.num / g1)
            .checked_mul(o.num / g2)
            .ok_or(overflow(op))?;
        let den = (self.den / g2)
            .checked_mul(o.den / g1)
            .ok_or(overflow(op))?;
        Self::new(num, den)
    }

    /// `self ÷ o`. Division by zero is refused.
    pub fn checked_div(&self, o: &Self) -> Result<Self, Error> {
        if o.num == 0 {
            return Err(Error::OutsideDomain {
                operation: "rational division",
                reason: "division by zero".into(),
            });
        }
        let reciprocal = Self::new(o.den, o.num)?;
        self.checked_mul(&reciprocal)
    }

    /// `|self|`.
    pub fn checked_abs(&self) -> Result<Self, Error> {
        if self.num < 0 {
            self.checked_neg()
        } else {
            Ok(*self)
        }
    }

    /// The nearest `f64`, within two units in the last place: the numerator and the
    /// denominator are each rounded once, and their quotient once more.
    pub fn to_f64(&self) -> f64 {
        self.num as f64 / self.den as f64
    }
}

/// `a/b` against `c/d` for positive `b` and `d`, exactly, without overflow: when the cross
/// products would overflow, it compares the integer parts, then the reciprocals of the
/// remainders, as Euclid's algorithm does.
fn compare(mut a: i128, mut b: i128, mut c: i128, mut d: i128) -> Ordering {
    loop {
        if let (Some(x), Some(y)) = (a.checked_mul(d), c.checked_mul(b)) {
            return x.cmp(&y);
        }
        let (qa, ra) = (a.div_euclid(b), a.rem_euclid(b));
        let (qc, rc) = (c.div_euclid(d), c.rem_euclid(d));
        if qa != qc {
            return qa.cmp(&qc);
        }
        match (ra == 0, rc == 0) {
            (true, true) => return Ordering::Equal,
            (true, false) => return Ordering::Less,
            (false, true) => return Ordering::Greater,
            // ra/b < rc/d exactly when d/rc < b/ra.
            (false, false) => (a, b, c, d) = (d, rc, b, ra),
        }
    }
}

impl Ord for Rational {
    fn cmp(&self, o: &Self) -> Ordering {
        compare(self.num, self.den, o.num, o.den)
    }
}

impl PartialOrd for Rational {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

impl From<i64> for Rational {
    fn from(n: i64) -> Self {
        Self::integer(n.into())
    }
}

impl fmt::Display for Rational {
    /// `p` for a whole number, otherwise `p/q`: the form [`Rational::from_str`] reads back.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.den == 1 {
            write!(f, "{}", self.num)
        } else {
            write!(f, "{}/{}", self.num, self.den)
        }
    }
}

impl FromStr for Rational {
    type Err = Error;

    /// Reads `p`, `p/q` or a decimal `p.ddd`, each with an optional leading `-`, exactly: the
    /// notebook's number grammar, `-?\d+(/\d+|\.\d+)?`. A decimal is the rational it names:
    /// `0.1` is `1/10`. Leading zeros are read, and the value is reduced.
    fn from_str(text: &str) -> Result<Self, Error> {
        let refuse = || Error::GrammarError {
            errors: vec![(1, format!("{text:?} is not a rational number"))],
        };
        let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        let (negative, body) = match text.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        let parse = |s: &str| {
            s.parse::<i128>()
                .map_err(|_| overflow("reading a rational"))
        };
        let value = if let Some((p, q)) = body.split_once('/') {
            if !digits(p) || !digits(q) {
                return Err(refuse());
            }
            Self::new(parse(p)?, parse(q)?)?
        } else if let Some((whole, frac)) = body.split_once('.') {
            if !digits(whole) || !digits(frac) {
                return Err(refuse());
            }
            let scale = u32::try_from(frac.len())
                .ok()
                .and_then(|n| 10i128.checked_pow(n))
                .ok_or(overflow("reading a rational"))?;
            let num = parse(whole)?
                .checked_mul(scale)
                .and_then(|w| parse(frac).ok().and_then(|f| w.checked_add(f)))
                .ok_or(overflow("reading a rational"))?;
            Self::new(num, scale)?
        } else {
            if !digits(body) {
                return Err(refuse());
            }
            Self::integer(parse(body)?)
        };
        if negative {
            value.checked_neg()
        } else {
            Ok(value)
        }
    }
}

impl Scalar for Rational {
    fn zero() -> Self {
        Self::ZERO
    }

    fn one() -> Self {
        Self::ONE
    }

    fn add(&self, o: &Self) -> Result<Self, Error> {
        self.checked_add(o)
    }

    fn mul(&self, o: &Self) -> Result<Self, Error> {
        self.checked_mul(o)
    }

    fn relu(&self) -> Self {
        if self.num > 0 {
            *self
        } else {
            Self::ZERO
        }
    }

    /// tanh of a rational is irrational except at 0, so exact mode refuses it.
    fn tanh(&self) -> Result<Self, Error> {
        Err(Error::InexactRefused { operation: "tanh" })
    }
}

/// A number of float mode: an `f64`, with tanh computed in the crate from `+ − × ÷`, so that it
/// gives the same bits on every platform; the platform's tanh does not (SPEC §6.1).
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Float(pub f64);

const LN2_HI: f64 = 6.931_471_803_691_238e-1;
const LN2_LO: f64 = 1.908_214_929_270_587_7e-10;

/// e^x − 1 by its Taylor series, summed until a term no longer changes the sum. Used for
/// |x| ≤ 0.35, where it needs at most 17 terms.
fn expm1_series(x: f64) -> f64 {
    let (mut sum, mut term, mut k) = (x, x, 1.0);
    loop {
        k += 1.0;
        term *= x / k;
        let next = sum + term;
        if next == sum {
            return sum;
        }
        sum = next;
    }
}

/// e^x − 1 for 0 ≤ x ≤ 50: the series near 0, otherwise e^x = 2^k e^r with |r| ≤ ln 2 / 2.
fn expm1(x: f64) -> f64 {
    if x <= 0.35 {
        return expm1_series(x);
    }
    let k = (x / (LN2_HI + LN2_LO)).round();
    let r = (x - k * LN2_HI) - k * LN2_LO;
    // 2^k for 0 ≤ k ≤ 73, built from its bits: no call into the platform's maths library.
    let two_k = f64::from_bits(((k as u64) + 1023) << 52);
    (1.0 + expm1_series(r)) * two_k - 1.0
}

/// tanh, odd by construction: tanh(−x) is exactly −tanh(x).
fn tanh(x: f64) -> f64 {
    if x.is_nan() {
        return x;
    }
    let a = x.abs();
    // tanh(a) rounds to 1 for a > 19.1.
    let t = if a > 20.0 {
        1.0
    } else {
        let e = expm1(2.0 * a);
        e / (e + 2.0)
    };
    if x < 0.0 {
        -t
    } else {
        t
    }
}

impl Scalar for Float {
    fn zero() -> Self {
        Self(0.0)
    }

    fn one() -> Self {
        Self(1.0)
    }

    fn add(&self, o: &Self) -> Result<Self, Error> {
        Ok(Self(self.0 + o.0))
    }

    fn mul(&self, o: &Self) -> Result<Self, Error> {
        Ok(Self(self.0 * o.0))
    }

    fn relu(&self) -> Self {
        if self.0 > 0.0 {
            *self
        } else {
            Self(0.0)
        }
    }

    fn tanh(&self) -> Result<Self, Error> {
        Ok(Self(tanh(self.0)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(n: i128, d: i128) -> Rational {
        Rational::new(n, d).unwrap()
    }

    #[test]
    fn a_rational_is_reduced_with_a_positive_denominator() {
        let r = q(6, -4);
        assert_eq!((r.numerator(), r.denominator()), (-3, 2));
        assert_eq!(q(0, -7), Rational::ZERO);
        assert_eq!(q(10, 5), Rational::integer(2));
    }

    #[test]
    fn a_zero_denominator_is_refused() {
        assert_eq!(Rational::new(1, 0).unwrap_err().name(), "OutsideDomain");
    }

    #[test]
    fn arithmetic_is_exact() {
        // 1/3 + 1/6 = 1/2; 7/3 × 3/7 = 1; 1/10 three times is 3/10 exactly.
        assert_eq!(q(1, 3).checked_add(&q(1, 6)).unwrap(), q(1, 2));
        assert_eq!(q(7, 3).checked_mul(&q(3, 7)).unwrap(), Rational::ONE);
        let tenth = q(1, 10);
        let sum = tenth
            .checked_add(&tenth)
            .unwrap()
            .checked_add(&tenth)
            .unwrap();
        assert_eq!(sum, q(3, 10));
        assert_eq!(q(3, 4).checked_sub(&q(5, 4)).unwrap(), q(-1, 2));
        assert_eq!(
            q(3, 4).checked_div(&q(-3, 8)).unwrap(),
            Rational::integer(-2)
        );
        assert_eq!(q(-5, 7).checked_abs().unwrap(), q(5, 7));
        assert_eq!(q(-2, 4).checked_mul(&q(-4, 6)).unwrap(), q(1, 3));
    }

    #[test]
    fn division_by_zero_is_refused() {
        let e = Rational::ONE.checked_div(&Rational::ZERO).unwrap_err();
        assert_eq!(e.name(), "OutsideDomain");
    }

    #[test]
    fn overflow_is_refused_never_wrapped() {
        let big = Rational::integer(i128::MAX);
        assert_eq!(
            big.checked_add(&Rational::ONE).unwrap_err().name(),
            "Overflow"
        );
        assert_eq!(big.checked_mul(&big).unwrap_err().name(), "Overflow");
        let two_64 = Rational::integer(1 << 64);
        assert_eq!(two_64.checked_mul(&two_64).unwrap_err().name(), "Overflow");
        assert_eq!(
            Rational::integer(i128::MIN)
                .checked_neg()
                .unwrap_err()
                .name(),
            "Overflow"
        );
        assert_eq!(Rational::new(i128::MIN, -1).unwrap_err().name(), "Overflow");
    }

    #[test]
    fn ordering_is_exact_even_where_cross_products_overflow() {
        assert!(q(1, 3) < q(1, 2));
        assert!(q(-1, 2) < q(-1, 3));
        let a = q(i128::MAX - 1, i128::MAX);
        let b = q(i128::MAX - 2, i128::MAX - 1);
        // (M−1)/M − (M−2)/(M−1) = 1/(M(M−1)) > 0, though M(M−1) overflows.
        assert!(a > b);
        assert_eq!(a.cmp(&a), Ordering::Equal);
    }

    #[test]
    fn text_reads_back_what_display_writes() {
        for r in [q(7, 3), q(-3, 5), Rational::integer(-10), Rational::ZERO] {
            assert_eq!(r.to_string().parse::<Rational>().unwrap(), r);
        }
        assert_eq!("0.1".parse::<Rational>().unwrap(), q(1, 10));
        assert_eq!("-2.50".parse::<Rational>().unwrap(), q(-5, 2));
        assert_eq!("06/4".parse::<Rational>().unwrap(), q(3, 2));
        assert_eq!("-0.5".parse::<Rational>().unwrap(), q(-1, 2));
        for bad in [
            "", "-", "1/", "/2", "1.2.3", "1e3", " 1", "x", "nan", "inf", "+3", ".5", "3.", "1/-2",
            "1/2/3", "--1",
        ] {
            assert_eq!(bad.parse::<Rational>().unwrap_err().name(), "GrammarError");
        }
        assert_eq!(
            "1/0".parse::<Rational>().unwrap_err().name(),
            "OutsideDomain"
        );
    }

    #[test]
    fn the_crates_tanh_is_odd_and_close_to_the_true_value() {
        // Reference values of tanh, to 17 significant digits.
        let known = [
            (0.0, 0.0),
            (1e-9, 1e-9),
            (0.1, 0.099_667_994_624_955_82),
            (0.5, 0.462_117_157_260_009_76),
            (1.0, 0.761_594_155_955_764_9),
            (2.0, 0.964_027_580_075_816_9),
            (5.0, 0.999_909_204_262_595_1),
            (25.0, 1.0),
        ];
        for (x, want) in known {
            let got = Float(x).tanh().unwrap().0;
            assert!(
                (got - want).abs() <= 4.0 * f64::EPSILON * want.abs().max(1e-300),
                "tanh({x}) = {got}"
            );
            assert_eq!(Float(-x).tanh().unwrap().0, -got);
        }
    }

    #[test]
    fn relu_and_tanh_follow_the_scalar_law() {
        assert_eq!(q(-3, 2).relu(), Rational::ZERO);
        assert_eq!(q(3, 2).relu(), q(3, 2));
        assert_eq!(Rational::ONE.tanh().unwrap_err().name(), "InexactRefused");
    }
}
