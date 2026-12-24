//! `sample`: a sample quantile by a rule named by its number, and exact limits for a share.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - SAMPLE-QUANTILE a sample quantile by one of nine rules, the rule named by its number: [`quantile`], [`Quantile`], [`check_quantile`], [`RULES`], implemented
//! - SAMPLE-PROPORTION exact limits for a share of an endless pool, each limit enclosed between two fractions: [`proportion`], [`Proportion`], [`proportion_at_least`], [`check_proportion`], [`MAX_BITS`], [`DEFAULT_BITS`], implemented
//!
//! A quantile of a sample has nine rules in common use, and they differ. [`quantile`] takes the
//! rule by its number, 1 to 9, and has no default: with `n` values in order, `h = n·p + m`,
//! `j = ⌊h⌋` and `g = h − j`, the value is `(1 − γ)·x_j + γ·x_(j+1)`, where `m` and `γ` are the
//! rule's. An index below 1 means the first value and one above `n` the last. The answer is a
//! [`Quantile`]: the two order statistics, their places, the weight and the value, all exact.
//!
//! [`proportion`] gives the limits for the share of an endless pool from `x` successes in `n`
//! independent trials: the shares under which a count as low as `x` and a count as high as `x`
//! each keep a chance above `α/2`. The two limits are roots of polynomials, so each is enclosed
//! between two neighbours of a grid `2^-bits` and never rounded. [`proportion_at_least`] decides
//! exactly whether a stated share is at or below the lower limit.
//!
//! Each answer is checked without the method that made it: [`check_quantile`] counts the sample
//! and forms the rule over one denominator; [`check_proportion`] sums the other side of the
//! distribution. No float is formed anywhere.

use crate::ground::num::Rational;
use crate::ground::text::{hex, sha256};
use crate::ground::wide::{WideInteger, WideRational};
use crate::Error;

/// The number of rules: a rule is named by a number from 1 to 9.
pub const RULES: u8 = 9;

/// The finest grid a limit is enclosed on: `2^-64`.
pub const MAX_BITS: u32 = 64;

/// The grid a binding asks for where none is stated: `2^-16`.
pub const DEFAULT_BITS: u32 = 16;

/// The operation a refusal of the quantile names.
const QUANTILE: &str = "sample quantile";

/// The operation a refusal of the limits names.
const PROPORTION: &str = "sample proportion";

/// The limbs the quantile's arithmetic is given: the reduced value has at most 511 bits.
const INNER: u32 = 8;

fn outside(operation: &'static str, reason: String) -> Error {
    Error::OutsideDomain { operation, reason }
}

/// A header line, padded with spaces so that it and its line feed fill a multiple of 8 bytes.
fn head(mut line: String) -> Vec<u8> {
    while !(line.len() + 1).is_multiple_of(8) {
        line.push(' ');
    }
    line.push('\n');
    line.into_bytes()
}

/// A fraction as 32 bytes: the numerator, then the denominator, each an `i128` little-endian.
fn put(out: &mut Vec<u8>, r: &Rational) {
    out.extend_from_slice(&r.numerator().to_le_bytes());
    out.extend_from_slice(&r.denominator().to_le_bytes());
}

/// The fraction 32 bytes hold, where it is in lowest terms over a denominator of at least 1.
fn take(bytes: &[u8]) -> Option<Rational> {
    let part = |at: usize| {
        let field: [u8; 16] = bytes.get(at..at + 16)?.try_into().ok()?;
        Some(i128::from_le_bytes(field))
    };
    let (numerator, denominator) = (part(0)?, part(16)?);
    let r = Rational::new(numerator, denominator).ok()?;
    (denominator >= 1 && r.numerator() == numerator && r.denominator() == denominator).then_some(r)
}

/// Eight bytes as a `u64`, little-endian.
fn word(bytes: &[u8]) -> u64 {
    bytes
        .iter()
        .rev()
        .fold(0, |total, &b| (total << 8) | u64::from(b))
}

/// A sample quantile, with what it was formed from: the rule, the two order statistics and their
/// places, and the weight between them. `value = (1 − weight)·lower + weight·upper`.
///
/// [`Quantile::new`] only places the fields, so a false claim can be written; [`check_quantile`]
/// judges one against a sample.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::measure::sample::{quantile, Quantile};
/// let sample = [1, 2, 3, 4].map(Rational::integer);
/// let median = quantile(&sample, &Rational::new(1, 2)?, 7)?;
/// assert_eq!(median.value, Rational::new(5, 2)?);
/// assert_eq!(median.bytes().len(), 208);
/// assert_eq!(Quantile::read(&median.bytes())?, median);
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Quantile {
    /// The rule, 1 to 9.
    pub rule: u8,
    /// The share asked for, from 0 to 1.
    pub p: Rational,
    /// The number of values in the sample.
    pub count: u64,
    /// The place of the lower order statistic, counted from 1.
    pub lower_index: u64,
    /// The place of the upper one: `lower_index`, or one more.
    pub upper_index: u64,
    /// The weight of the upper order statistic, from 0 to 1.
    pub weight: Rational,
    /// The order statistic at `lower_index`.
    pub lower: Rational,
    /// The order statistic at `upper_index`.
    pub upper: Rational,
    /// The quantile: `(1 − weight)·lower + weight·upper`.
    pub value: Rational,
}

impl Quantile {
    /// A claim with these fields. Nothing is judged here.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        rule: u8,
        p: Rational,
        count: u64,
        lower_index: u64,
        upper_index: u64,
        weight: Rational,
        lower: Rational,
        upper: Rational,
        value: Rational,
    ) -> Self {
        Self {
            rule,
            p,
            count,
            lower_index,
            upper_index,
            weight,
            lower,
            upper,
            value,
        }
    }

    /// The canonical bytes, 208 of them: the line `sample quantile <rule>` padded to 24 bytes;
    /// `count`, `lower_index` and `upper_index`, each a `u64` little-endian; then `p`, `weight`,
    /// `lower`, `upper` and `value`, each 32 bytes, the numerator and then the denominator as
    /// `i128` little-endian.
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = head(format!("sample quantile {}", self.rule));
        for field in [self.count, self.lower_index, self.upper_index] {
            out.extend_from_slice(&field.to_le_bytes());
        }
        for field in [&self.p, &self.weight, &self.lower, &self.upper, &self.value] {
            put(&mut out, field);
        }
        out
    }

    /// The value whose canonical bytes these are. Any other length, any other line, a rule that is
    /// not a digit from 1 to 9 and a fraction not in lowest terms are refused. The claim itself is
    /// not judged: that is [`check_quantile`]'s.
    pub fn read(bytes: &[u8]) -> Result<Self, Error> {
        let refuse = |reason: &str| outside("reading a sample quantile", reason.into());
        if bytes.len() != 208 {
            return Err(refuse("the length is not 208 bytes"));
        }
        let rule = bytes[16].wrapping_sub(b'0');
        if !(1..=RULES).contains(&rule) || bytes[..24] != head(format!("sample quantile {rule}")) {
            return Err(refuse(
                "the bytes do not begin with the line `sample quantile <rule>`, the rule a digit from 1 to 9",
            ));
        }
        let mut fractions = bytes[48..]
            .as_chunks::<32>()
            .0
            .iter()
            .map(|chunk| take(chunk));
        let mut next = || {
            fractions.next().flatten().ok_or_else(|| {
                refuse("a fraction is not in lowest terms over a denominator of at least 1")
            })
        };
        Ok(Self {
            rule,
            count: word(&bytes[24..32]),
            lower_index: word(&bytes[32..40]),
            upper_index: word(&bytes[40..48]),
            p: next()?,
            weight: next()?,
            lower: next()?,
            upper: next()?,
            value: next()?,
        })
    }

    /// The SHA-256 of the bytes, in lowercase hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }
}

/// The floor `j` of `h = n·p + m` and the weight `γ` of the rule, formed wide.
fn place(n: u64, p: &Rational, rule: u8) -> Result<(i128, WideRational), Error> {
    let part = |numerator: i128, denominator: i128| {
        WideRational::new(
            &WideInteger::new(numerator, INNER)?,
            &WideInteger::new(denominator, INNER)?,
        )
    };
    let p = WideRational::from_rational(p, INNER)?;
    let (zero, one) = (part(0, 1)?, part(1, 1)?);
    let m = match rule {
        3 => part(-1, 2)?,
        5 => part(1, 2)?,
        6 => p.clone(),
        7 => one.checked_sub(&p)?,
        8 => p.checked_add(&one)?.checked_mul(&part(1, 3)?)?,
        9 => p.checked_mul(&part(1, 4)?)?.checked_add(&part(3, 8)?)?,
        _ => zero.clone(),
    };
    let h = part(i128::from(n), 1)?.checked_mul(&p)?.checked_add(&m)?;
    let floor = h.numerator().div_rem(h.denominator())?.quotient;
    let j = floor.to_i128()?;
    let g = h.checked_sub(&WideRational::integer(&floor))?;
    let whole = g == zero;
    let gamma = match rule {
        1 if whole => zero,
        2 if whole => part(1, 2)?,
        3 if whole && j % 2 == 0 => zero,
        1..=3 => one,
        _ => g,
    };
    Ok((j, gamma))
}

/// `(1 − γ)·lower + γ·upper`, formed wide and narrowed once.
fn mix(gamma: &WideRational, lower: &Rational, upper: &Rational) -> Result<Rational, Error> {
    let one = WideRational::from_rational(&Rational::ONE, INNER)?;
    let low = one
        .checked_sub(gamma)?
        .checked_mul(&WideRational::from_rational(lower, INNER)?)?;
    let high = gamma.checked_mul(&WideRational::from_rational(upper, INNER)?)?;
    low.checked_add(&high)?.to_rational()
}

/// The quantile of a sample at `p` by the rule of that number, 1 to 9; no rule is a default.
///
/// `sorted` is the sample in non-decreasing order, and no copy of it is made. With `n` its
/// length, `h = n·p + m`, `j = ⌊h⌋` and `g = h − j`, the value is `(1 − γ)·x_j + γ·x_(j+1)`:
///
/// | Rule | `m` | `γ` |
/// |--:|---|---|
/// | 1 | 0 | 0 where `g = 0`, otherwise 1 |
/// | 2 | 0 | 1/2 where `g = 0`, otherwise 1 |
/// | 3 | −1/2 | 0 where `g = 0` and `j` is even, otherwise 1 |
/// | 4 | 0 | `g` |
/// | 5 | 1/2 | `g` |
/// | 6 | `p` | `g` |
/// | 7 | 1 − `p` | `g` |
/// | 8 | (`p` + 1)/3 | `g` |
/// | 9 | `p`/4 + 3/8 | `g` |
///
/// An index below 1 is taken as 1 and one above `n` as `n`, so every rule answers for every `p`
/// from 0 to 1 and the value never leaves the sample's range.
///
/// Refused, the first that holds: a rule outside 1 to 9, `p` outside 0 to 1, an empty sample and
/// a sample not in order, each as [`Error::OutsideDomain`]; then a weight or a value that does
/// not fit a [`Rational`], as [`Error::Overflow`]. The arithmetic is wide inside, so nothing
/// overflows on the way to a value that fits.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::measure::sample::quantile;
/// let sample = [1, 2, 4, 8, 16].map(Rational::integer);
/// let q = quantile(&sample, &Rational::new(3, 4)?, 8)?;
/// assert_eq!((q.lower_index, q.upper_index), (4, 5));
/// assert_eq!(q.weight, Rational::new(1, 3)?);
/// assert_eq!(q.value, Rational::new(32, 3)?);
/// assert_eq!(quantile(&sample, &Rational::new(3, 4)?, 1)?.value, Rational::integer(8));
/// assert!(quantile(&sample, &Rational::new(3, 4)?, 0).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn quantile(sorted: &[Rational], p: &Rational, rule: u8) -> Result<Quantile, Error> {
    if !(1..=RULES).contains(&rule) {
        return Err(outside(
            QUANTILE,
            format!("a rule is a number from 1 to {RULES}, and {rule} was given"),
        ));
    }
    if *p < Rational::ZERO || *p > Rational::ONE {
        return Err(outside(
            QUANTILE,
            format!("p lies from 0 to 1, and {p} was given"),
        ));
    }
    if sorted.is_empty() {
        return Err(outside(QUANTILE, "the sample is empty".into()));
    }
    if let Some(at) = sorted.windows(2).position(|pair| pair[0] > pair[1]) {
        return Err(outside(
            QUANTILE,
            format!(
                "the sample is not in order: value {} is above value {}",
                at + 1,
                at + 2
            ),
        ));
    }
    let overflow = |_| Error::Overflow {
        operation: QUANTILE,
    };
    let count = sorted.len() as u64;
    let (j, gamma) = place(count, p, rule).map_err(overflow)?;
    let clamp = |index: i128| index.clamp(1, i128::from(count)) as u64;
    let (lower_index, upper_index) = (clamp(j), clamp(j + 1));
    let lower = sorted[lower_index as usize - 1];
    let upper = sorted[upper_index as usize - 1];
    let weight = gamma.to_rational().map_err(overflow)?;
    let value = if weight == Rational::ZERO {
        lower
    } else if weight == Rational::ONE {
        upper
    } else {
        mix(&gamma, &lower, &upper).map_err(overflow)?
    };
    Ok(Quantile {
        rule,
        p: *p,
        count,
        lower_index,
        upper_index,
        weight,
        lower,
        upper,
        value,
    })
}

/// The checker's arithmetic, in whole numbers alone: `h` over one denominator, its floor and
/// remainder, the weight as a pair, and the value by cross-multiplication.
fn quantile_holds(n: u64, c: &Quantile) -> Result<bool, Error> {
    let int = |value: i128| WideInteger::new(value, 2 * INNER);
    // h = ((scale·n + extra)·a + shift·q) / (scale·q), with p = a/q.
    let (scale, extra, shift): (i128, i128, i128) = match c.rule {
        3 => (2, 0, -1),
        5 => (2, 0, 1),
        6 => (1, 1, 0),
        7 => (1, -1, 1),
        8 => (3, 1, 1),
        9 => (8, 2, 3),
        _ => (1, 0, 0),
    };
    let (a, q) = (int(c.p.numerator())?, int(c.p.denominator())?);
    let top = int(scale * i128::from(n) + extra)?
        .checked_mul(&a)?
        .checked_add(&int(shift)?.checked_mul(&q)?)?;
    let bottom = int(scale)?.checked_mul(&q)?;
    let split = top.div_rem(&bottom)?;
    let j = split.quotient.to_i128()?;
    let whole = split.remainder.signum() == 0;
    let (gamma_top, gamma_bottom) = match c.rule {
        1 if whole => (int(0)?, int(1)?),
        2 if whole => (int(1)?, int(2)?),
        3 if whole && j.rem_euclid(2) == 0 => (int(0)?, int(1)?),
        1..=3 => (int(1)?, int(1)?),
        _ => (split.remainder, bottom),
    };
    let placed = |index: i128| index.max(1).min(i128::from(n));
    if i128::from(c.lower_index) != placed(j) || i128::from(c.upper_index) != placed(j + 1) {
        return Ok(false);
    }
    let weight_top = int(c.weight.numerator())?.checked_mul(&gamma_bottom)?;
    if weight_top != gamma_top.checked_mul(&int(c.weight.denominator())?)? {
        return Ok(false);
    }
    // (bottom − top)·lower + top·upper = bottom·value, each fraction cleared of its denominator.
    let term = |weight: &WideInteger, numerator: i128, first: i128, second: i128| {
        weight
            .checked_mul(&int(numerator)?)?
            .checked_mul(&int(first)?)?
            .checked_mul(&int(second)?)
    };
    let (l, u, v) = (&c.lower, &c.upper, &c.value);
    let low = term(
        &gamma_bottom.checked_sub(&gamma_top)?,
        l.numerator(),
        u.denominator(),
        v.denominator(),
    )?;
    let high = term(&gamma_top, u.numerator(), l.denominator(), v.denominator())?;
    let claimed = term(
        &gamma_bottom,
        v.numerator(),
        l.denominator(),
        u.denominator(),
    )?;
    Ok(low.checked_add(&high)? == claimed)
}

/// Whether `claimed` is the quantile of `sample` that it says it is. The sample may be in any
/// order: it is counted, never sorted, and [`quantile`] is not called.
///
/// True exactly when the claim's count is the sample's and at least 1, its rule and `p` are
/// within their ranges, `lower` and `upper` are the order statistics at the two places (a value
/// `v` is the one at place `i` where fewer than `i` values lie below `v` and at least `i` lie at
/// or below it), the two places and the weight are the rule's, and the value is
/// `(1 − weight)·lower + weight·upper`. A claim outside the domain is `false`, not a refusal.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::measure::sample::{check_quantile, quantile, Quantile};
/// let sample = [1, 2, 4, 8, 16].map(Rational::integer);
/// let q = quantile(&sample, &Rational::new(2, 5)?, 6)?;
/// let shuffled = [8, 1, 16, 4, 2].map(Rational::integer);
/// assert!(check_quantile(&shuffled, &q)?);
/// let forged = Quantile::new(
///     q.rule, q.p, q.count, q.lower_index, q.upper_index, q.weight, q.lower, q.upper,
///     Rational::integer(3),
/// );
/// assert!(!check_quantile(&sample, &forged)?);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn check_quantile(sample: &[Rational], claimed: &Quantile) -> Result<bool, Error> {
    let n = sample.len() as u64;
    if n == 0
        || claimed.count != n
        || !(1..=RULES).contains(&claimed.rule)
        || claimed.p < Rational::ZERO
        || claimed.p > Rational::ONE
    {
        return Ok(false);
    }
    let ranked = |value: &Rational, index: u64| {
        let below = sample.iter().filter(|s| *s < value).count() as u64;
        let at_most = sample.iter().filter(|s| *s <= value).count() as u64;
        below < index && index <= at_most
    };
    if !ranked(&claimed.lower, claimed.lower_index) || !ranked(&claimed.upper, claimed.upper_index)
    {
        return Ok(false);
    }
    quantile_holds(n, claimed).map_err(|_| Error::Overflow {
        operation: QUANTILE,
    })
}

/// The limits for a share of an endless pool, each enclosed on the grid `2^-bits`.
///
/// For `successes` in `trials`, at `alpha`: the true lower limit `L` satisfies
/// `lower ≤ L < lower + 2^-bits` (and `lower` is exactly 0 where there is no success), and the
/// true upper limit `U` satisfies `upper − 2^-bits < U ≤ upper` (exactly 1 where every trial is a
/// success). `bits` is the grid reached, which is lower than the grid asked where the budget
/// ended first.
///
/// [`Proportion::new`] only places the fields; [`check_proportion`] judges a claim.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::measure::sample::{proportion, Proportion};
/// let limits = proportion(3, 10, &Rational::new(1, 20)?, 8, 64)?;
/// assert_eq!((limits.lower, limits.upper), (Rational::new(17, 256)?, Rational::new(21, 32)?));
/// assert_eq!(limits.bytes().len(), 136);
/// assert_eq!(Proportion::read(&limits.bytes())?, limits);
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Proportion {
    /// The successes counted.
    pub successes: u64,
    /// The trials made.
    pub trials: u64,
    /// The chance left outside the limits, strictly between 0 and 1; half of it to each side.
    pub alpha: Rational,
    /// The grid reached: both ends are multiples of `2^-bits`.
    pub bits: u32,
    /// The grid point at or below the lower limit, the limit less than one step above it.
    pub lower: Rational,
    /// The grid point at or above the upper limit, the limit less than one step below it.
    pub upper: Rational,
}

impl Proportion {
    /// A claim with these fields. Nothing is judged here.
    pub fn new(
        successes: u64,
        trials: u64,
        alpha: Rational,
        bits: u32,
        lower: Rational,
        upper: Rational,
    ) -> Self {
        Self {
            successes,
            trials,
            alpha,
            bits,
            lower,
            upper,
        }
    }

    /// The canonical bytes, 136 of them: the line `sample proportion <bits>` padded to 24 bytes;
    /// `successes` and `trials`, each a `u64` little-endian; then `alpha`, `lower` and `upper`,
    /// each 32 bytes, the numerator and then the denominator as `i128` little-endian.
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = head(format!("sample proportion {}", self.bits));
        out.extend_from_slice(&self.successes.to_le_bytes());
        out.extend_from_slice(&self.trials.to_le_bytes());
        for field in [&self.alpha, &self.lower, &self.upper] {
            put(&mut out, field);
        }
        out
    }

    /// The value whose canonical bytes these are. Any other length, any other line, bits above 64
    /// or not written as a plain decimal number, and a fraction not in lowest terms are refused.
    /// The claim itself is not judged: that is [`check_proportion`]'s.
    pub fn read(bytes: &[u8]) -> Result<Self, Error> {
        let refuse = |reason: &str| outside("reading a sample proportion", reason.into());
        if bytes.len() != 136 {
            return Err(refuse("the length is not 136 bytes"));
        }
        let bits = std::str::from_utf8(&bytes[..24])
            .ok()
            .and_then(|line| line.strip_prefix("sample proportion "))
            .and_then(|rest| rest.trim_end().parse::<u32>().ok())
            .filter(|bits| {
                *bits <= MAX_BITS && bytes[..24] == head(format!("sample proportion {bits}"))
            })
            .ok_or_else(|| {
                refuse(
                    "the bytes do not begin with the line `sample proportion <bits>`, the bits from 0 to 64",
                )
            })?;
        let mut fractions = bytes[40..]
            .as_chunks::<32>()
            .0
            .iter()
            .map(|chunk| take(chunk));
        let mut next = || {
            fractions.next().flatten().ok_or_else(|| {
                refuse("a fraction is not in lowest terms over a denominator of at least 1")
            })
        };
        Ok(Self {
            successes: word(&bytes[24..32]),
            trials: word(&bytes[32..40]),
            bits,
            alpha: next()?,
            lower: next()?,
            upper: next()?,
        })
    }

    /// The SHA-256 of the bytes, in lowercase hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }
}

/// The two refusals every request for limits begins with.
fn asked(successes: u64, trials: u64, alpha: &Rational) -> Result<(), Error> {
    if successes > trials {
        return Err(outside(
            PROPORTION,
            format!("{successes} successes are more than the {trials} trials"),
        ));
    }
    if *alpha <= Rational::ZERO || *alpha >= Rational::ONE {
        return Err(outside(
            PROPORTION,
            format!("alpha lies strictly between 0 and 1, and {alpha} was given"),
        ));
    }
    Ok(())
}

/// Whether numbers below `2^(width·trials + 192)` fit the budget: `⌈width·trials/64⌉ + 3` limbs.
/// With no trial nothing is compared, and every budget is enough.
fn fits(width: u32, trials: u64, budget: u32) -> bool {
    trials == 0 || (u128::from(width) * u128::from(trials)).div_ceil(64) + 3 <= u128::from(budget)
}

/// `base^n`, by steps of the largest power of the base that fits 127 bits.
fn power(base: u128, n: u64, budget: u32) -> Result<WideInteger, Error> {
    let (mut step, mut count) = (base, 1u64);
    while count < n {
        match step.checked_mul(base) {
            Some(next) if next <= i128::MAX as u128 => {
                step = next;
                count += 1;
            }
            _ => break,
        }
    }
    let step = WideInteger::new(step as i128, budget)?;
    let single = WideInteger::new(base as i128, budget)?;
    let mut out = WideInteger::new(1, budget)?;
    for _ in 0..n / count {
        out = out.checked_mul(&step)?;
    }
    for _ in 0..n % count {
        out = out.checked_mul(&single)?;
    }
    Ok(out)
}

/// Whether a tail of the binomial distribution is at most `α/2`: the sum of
/// `C(n, l)·rare^l·common^(n−l)` over `l = 0 ..= span`, times `2·den(α)`, against
/// `num(α)·(rare + common)^n`. One pass: the term `C(n, l)·rare^l` grows by its recurrence and the
/// sum is carried by Horner's rule in `common`. Both parts are at least 1 and below `2^127`.
fn tail_small(
    n: u64,
    span: u64,
    rare: u128,
    common: u128,
    alpha: &Rational,
    budget: u32,
) -> Result<bool, Error> {
    let int = |value: u128| WideInteger::new(value as i128, budget);
    let (rare_wide, common_wide) = (int(rare)?, int(common)?);
    let (mut term, mut sum) = (int(1)?, int(0)?);
    for l in 0..=n {
        sum = sum.checked_mul(&common_wide)?;
        if l <= span {
            sum = sum.checked_add(&term)?;
        }
        if l < span {
            term = term
                .checked_mul(&int(u128::from(n - l))?)?
                .checked_mul(&rare_wide)?
                .div_rem(&int(u128::from(l) + 1)?)?
                .quotient;
        }
    }
    let whole = power(rare + common, n, budget)?;
    let left = sum
        .checked_mul(&int(2)?)?
        .checked_mul(&WideInteger::new(alpha.denominator(), budget)?)?;
    Ok(left <= WideInteger::new(alpha.numerator(), budget)?.checked_mul(&whole)?)
}

/// The limits for the share of an endless pool, from `successes` in `trials` independent trials,
/// each limit enclosed on the grid `2^-bits`.
///
/// The limits are those of the shares `π` under which a count of at most `successes` and a count
/// of at least `successes` each have a chance above `alpha/2`. The lower limit is 0 where there
/// is no success and the upper is 1 where every trial is one; otherwise each is the root of a
/// polynomial and is enclosed, never rounded: `lower` is the largest grid point at which the
/// chance of at least `successes` is at most `alpha/2`, and `upper` the smallest at which the
/// chance of at most `successes` is. So `[lower, upper]` holds every share the data leave
/// standing, and it covers the true share with a chance of at least `1 − alpha` whatever that
/// share is.
///
/// The grid is halved level by level, each level decided by one comparison of whole numbers a
/// side, under `budget` limbs. Level `j` is done exactly when `⌈j·trials/64⌉ + 3 ≤ budget`; at
/// the first level that is not, the function returns the ends reached, with `bits` below what
/// was asked: a true and coarser enclosure. With no trial nothing is compared.
///
/// Refused, the first that holds: successes above trials, `alpha` not strictly between 0 and 1,
/// `bits` outside 1 to [`MAX_BITS`], each as [`Error::OutsideDomain`]; a budget outside the wide
/// numbers' range, as they refuse it; and [`Error::BudgetSpent`] where the first level itself
/// does not fit, so nothing was done.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::measure::sample::proportion;
/// let alpha = Rational::new(1, 20)?;
/// let limits = proportion(15, 30, &alpha, 16, 64)?;
/// assert_eq!(limits.bits, 16);
/// assert_eq!(limits.lower, Rational::new(10255, 32768)?);
/// assert_eq!(limits.upper, Rational::new(22513, 32768)?);
/// // Six limbs end after level 6: a coarser pair that holds the finer one.
/// let coarse = proportion(15, 30, &alpha, 16, 6)?;
/// assert_eq!(coarse.bits, 6);
/// assert_eq!((coarse.lower, coarse.upper), (Rational::new(5, 16)?, Rational::new(11, 16)?));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn proportion(
    successes: u64,
    trials: u64,
    alpha: &Rational,
    bits: u32,
    budget: u32,
) -> Result<Proportion, Error> {
    asked(successes, trials, alpha)?;
    if !(1..=MAX_BITS).contains(&bits) {
        return Err(outside(
            PROPORTION,
            format!("a grid has 1 to {MAX_BITS} bits, and {bits} were asked"),
        ));
    }
    WideInteger::new(0, budget)?;
    let (mut low, mut high, mut reached) = (0u128, 1u128, 0u32);
    for level in 1..=bits {
        if !fits(level, trials, budget) {
            break;
        }
        let grid = 1u128 << level;
        (low, high) = (2 * low, 2 * high);
        // The chance of at least `successes` at (low + 1)/grid: the terms from `successes` up.
        if successes >= 1
            && tail_small(
                trials,
                trials - successes,
                grid - (low + 1),
                low + 1,
                alpha,
                budget,
            )?
        {
            low += 1;
        }
        // The chance of at most `successes` at (high − 1)/grid: the terms from 0 to `successes`.
        if successes < trials
            && tail_small(
                trials,
                successes,
                high - 1,
                grid - (high - 1),
                alpha,
                budget,
            )?
        {
            high -= 1;
        }
        reached = level;
    }
    if reached == 0 {
        return Err(Error::BudgetSpent { budget });
    }
    let grid = (1u128 << reached) as i128;
    Ok(Proportion {
        successes,
        trials,
        alpha: *alpha,
        bits: reached,
        lower: Rational::new(low as i128, grid)?,
        upper: Rational::new(high as i128, grid)?,
    })
}

/// Whether `share` is at or below the lower limit for `successes` in `trials` at `alpha`: an
/// exact decision, with no enclosure.
///
/// True exactly when `share` is 0, or there is a success and the chance of at least `successes`
/// under `share` is at most `alpha/2`. It is the one way "at least this share" is said.
///
/// Refused, the first that holds: successes above trials, `alpha` not strictly between 0 and 1, a
/// share outside 0 to 1, each as [`Error::OutsideDomain`]; a budget outside the wide numbers'
/// range; and [`Error::BudgetSpent`] where a sum is needed and `⌈w·trials/64⌉ + 3` limbs pass the
/// budget, `w` the least whole number with `2^w` at or above the share's denominator. So a share
/// on the grid `2^-j` is decided under the budget that level `j` of [`proportion`] needs.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::measure::sample::proportion_at_least;
/// let alpha = Rational::new(1, 20)?;
/// assert!(proportion_at_least(30, 30, &alpha, &Rational::new(7, 8)?, 64)?);
/// assert!(!proportion_at_least(30, 30, &alpha, &Rational::new(8, 9)?, 64)?);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn proportion_at_least(
    successes: u64,
    trials: u64,
    alpha: &Rational,
    share: &Rational,
    budget: u32,
) -> Result<bool, Error> {
    asked(successes, trials, alpha)?;
    if *share < Rational::ZERO || *share > Rational::ONE {
        return Err(outside(
            PROPORTION,
            format!("a share lies from 0 to 1, and {share} was given"),
        ));
    }
    WideInteger::new(0, budget)?;
    if *share == Rational::ZERO {
        return Ok(true);
    }
    if successes == 0 || *share == Rational::ONE {
        return Ok(false);
    }
    let (part, all) = (share.numerator() as u128, share.denominator() as u128);
    // The least width with 2^width at or above the denominator, so a grid point costs its level.
    if !fits(128 - (all - 1).leading_zeros(), trials, budget) {
        return Err(Error::BudgetSpent { budget });
    }
    tail_small(trials, trials - successes, all - part, part, alpha, budget)
}

/// The checker's sum, by its own loop and the other side of the distribution: whether the sum of
/// `C(n, l)·rare^l·common^(n−l)` over the `terms` values `l = 0 .. terms`, times `2·den(α)`, is at
/// least `(2·den(α) − num(α))·(rare + common)^n`. Each term is made from the one before.
fn rest_large(
    n: u64,
    terms: u64,
    rare: u128,
    common: u128,
    alpha: &Rational,
    budget: u32,
) -> Result<bool, Error> {
    let int = |value: u128| WideInteger::new(value as i128, budget);
    let (rare_wide, common_wide, both) = (int(rare)?, int(common)?, int(rare + common)?);
    let (mut term, mut whole, mut sum) = (int(1)?, int(1)?, int(0)?);
    for _ in 0..n {
        term = term.checked_mul(&common_wide)?;
        whole = whole.checked_mul(&both)?;
    }
    for l in 0..terms {
        sum = sum.checked_add(&term)?;
        if l + 1 < terms {
            term = term
                .checked_mul(&int(u128::from(n - l))?)?
                .checked_mul(&rare_wide)?
                .div_rem(&int(u128::from(l) + 1)?)?
                .quotient
                .div_rem(&common_wide)?
                .quotient;
        }
    }
    let denominator = WideInteger::new(alpha.denominator(), budget)?;
    let twice = denominator.checked_add(&denominator)?;
    let rest = twice.checked_sub(&WideInteger::new(alpha.numerator(), budget)?)?;
    Ok(sum.checked_mul(&twice)? >= rest.checked_mul(&whole)?)
}

/// Whether `claimed` is the enclosure of the limits that it says it is. [`proportion`] is not
/// called, and no sum of its is formed again: where it sums the terms from the count seen
/// outwards, this sums the others and compares with `1 − alpha/2`.
///
/// True exactly when the fields are in the domain; both ends are multiples of `2^-bits` from 0
/// to 1; `lower` is 0 where there is no success, and otherwise the chance of at least
/// `successes` is at most `alpha/2` at `lower` and above it one step higher; `upper` is 1 where
/// every trial is a success, and otherwise the chance of at most `successes` is at most
/// `alpha/2` at `upper` and above it one step lower. A claim with `bits` 0 is judged on the grid
/// of 0 and 1, where only the whole range passes.
///
/// A claim outside the domain is `false`. Refused: a budget outside the wide numbers' range,
/// first; and [`Error::BudgetSpent`] where a sum is needed and `⌈bits·trials/64⌉ + 3` limbs pass
/// the budget. The work is that of the terms the method left out, at most four sums.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::measure::sample::{check_proportion, proportion, Proportion};
/// let alpha = Rational::new(1, 20)?;
/// let limits = proportion(3, 10, &alpha, 8, 64)?;
/// assert!(check_proportion(&limits, 64)?);
/// let step = Rational::new(1, 256)?;
/// let moved = Proportion::new(3, 10, alpha, 8, limits.lower.checked_add(&step)?, limits.upper);
/// assert!(!check_proportion(&moved, 64)?);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn check_proportion(claimed: &Proportion, budget: u32) -> Result<bool, Error> {
    WideInteger::new(0, budget)?;
    let (x, n, alpha) = (claimed.successes, claimed.trials, &claimed.alpha);
    if x > n || *alpha <= Rational::ZERO || *alpha >= Rational::ONE || claimed.bits > MAX_BITS {
        return Ok(false);
    }
    let grid = 1u128 << claimed.bits;
    // An end as its numerator on the grid, where it is a grid point from 0 to 1.
    let on_grid = |end: &Rational| {
        let (top, bottom) = (end.numerator(), end.denominator());
        (0 <= top && top <= bottom && bottom.count_ones() == 1 && bottom as u128 <= grid)
            .then(|| top as u128 * (grid / bottom as u128))
    };
    let (Some(low), Some(high)) = (on_grid(&claimed.lower), on_grid(&claimed.upper)) else {
        return Ok(false);
    };
    // What needs no sum: the fixed ends, and an end at which the chance is 1.
    if (x == 0 && low != 0)
        || (x == n && high != grid)
        || (x >= 1 && low == grid)
        || (x < n && high == 0)
    {
        return Ok(false);
    }
    let inside = |point: u128| 0 < point && point < grid;
    let summed = (x >= 1 && (inside(low) || inside(low + 1)))
        || (x < n && (inside(high) || inside(high - 1)));
    if summed && (u128::from(claimed.bits) * u128::from(n)).div_ceil(64) + 3 > u128::from(budget) {
        return Err(Error::BudgetSpent { budget });
    }
    // The chance of at least x at point/grid is at most alpha/2: by the terms below x.
    let up_small = |point: u128| {
        if inside(point) {
            rest_large(n, x, point, grid - point, alpha, budget)
        } else {
            Ok(point == 0)
        }
    };
    // The chance of at most x at point/grid is at most alpha/2: by the terms above x.
    let down_small = |point: u128| {
        if inside(point) {
            rest_large(n, n - x, grid - point, point, alpha, budget)
        } else {
            Ok(point == grid)
        }
    };
    Ok((x == 0 || (up_small(low)? && !up_small(low + 1)?))
        && (x == n || (down_small(high)? && !down_small(high - 1)?)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::wide::{DEFAULT_LIMBS, MAX_LIMBS};

    fn r(text: &str) -> Rational {
        text.parse().unwrap()
    }

    fn whole(values: &[i128]) -> Vec<Rational> {
        values.iter().map(|&v| Rational::integer(v)).collect()
    }

    fn domain(e: Result<impl std::fmt::Debug, Error>, operation: &str) {
        match e {
            Err(Error::OutsideDomain { operation: o, .. }) => assert_eq!(o, operation),
            other => panic!("expected OutsideDomain of {operation}, got {other:?}"),
        }
    }

    /// The table of the nine rules in plain fractions, apart from the method: `(j, γ)`.
    fn table(n: i128, p: Rational, rule: u8) -> (i128, Rational) {
        let add = |a: Rational, b: Rational| a.checked_add(&b).unwrap();
        let mul = |a: Rational, b: Rational| a.checked_mul(&b).unwrap();
        let m = match rule {
            3 => r("-1/2"),
            5 => r("1/2"),
            6 => p,
            7 => Rational::ONE.checked_sub(&p).unwrap(),
            8 => mul(add(p, Rational::ONE), r("1/3")),
            9 => add(mul(p, r("1/4")), r("3/8")),
            _ => Rational::ZERO,
        };
        let h = add(mul(Rational::integer(n), p), m);
        let j = h.numerator().div_euclid(h.denominator());
        let g = h.checked_sub(&Rational::integer(j)).unwrap();
        let gamma = match rule {
            1 if g == Rational::ZERO => Rational::ZERO,
            2 if g == Rational::ZERO => r("1/2"),
            3 if g == Rational::ZERO && j.rem_euclid(2) == 0 => Rational::ZERO,
            1..=3 => Rational::ONE,
            _ => g,
        };
        (j, gamma)
    }

    fn values(sample: &[Rational], p: &str) -> Vec<String> {
        (1..=RULES)
            .map(|rule| quantile(sample, &r(p), rule).unwrap().value.to_string())
            .collect()
    }

    #[test]
    fn the_worked_values_of_each_rule() {
        let five = whole(&[1, 2, 4, 8, 16]);
        let expected = [
            (1, 2, "1", "2"),
            (1, 2, "1", "2"),
            (1, 1, "1", "1"),
            (1, 2, "1/4", "5/4"),
            (1, 2, "3/4", "7/4"),
            (1, 2, "1/2", "3/2"),
            (2, 3, "0", "2"),
            (1, 2, "2/3", "5/3"),
            (1, 2, "11/16", "27/16"),
        ];
        for (rule, (lower, upper, weight, value)) in (1..=RULES).zip(expected) {
            let q = quantile(&five, &r("1/4"), rule).unwrap();
            assert_eq!(
                (q.lower_index, q.upper_index),
                (lower, upper),
                "rule {rule}"
            );
            assert_eq!((q.weight, q.value), (r(weight), r(value)), "rule {rule}");
            assert_eq!((q.rule, q.count, q.p), (rule, 5, r("1/4")));
        }
        assert_eq!(values(&five, "0"), ["1"; 9]);
        assert_eq!(values(&five, "1"), ["16"; 9]);
        assert_eq!(
            values(&five, "1/2"),
            ["4", "4", "2", "3", "4", "4", "4", "4", "4"]
        );
        assert_eq!(
            values(&five, "3/4"),
            ["8", "8", "8", "7", "10", "12", "8", "32/3", "21/2"]
        );
        assert_eq!(
            values(&five, "2/5"),
            ["2", "3", "2", "2", "3", "14/5", "16/5", "44/15", "59/20"]
        );
        assert_eq!(
            values(&five, "1/10"),
            ["1", "1", "1", "1", "1", "1", "7/5", "1", "1"]
        );
        assert_eq!(
            values(&whole(&[1, 2, 3, 4]), "1/2"),
            ["2", "5/2", "2", "2", "5/2", "5/2", "5/2", "5/2", "5/2"]
        );
        assert_eq!(values(&whole(&[7]), "1/3"), ["7"; 9]);
        assert_eq!(
            values(&whole(&[1, 2, 2]), "1/2"),
            ["2", "2", "2", "3/2", "2", "2", "2", "2", "2"]
        );
    }

    #[test]
    fn the_ends_of_i128_are_formed_wide() {
        let ends = whole(&[i128::MIN, i128::MAX]);
        for rule in 1..=RULES {
            let q = quantile(&ends, &r("1/2"), rule).unwrap();
            let expected = match rule {
                1 | 4 => (1, 2, r("0"), Rational::integer(i128::MIN)),
                3 => (1, 1, r("1"), Rational::integer(i128::MIN)),
                _ => (1, 2, r("1/2"), r("-1/2")),
            };
            assert_eq!(
                (q.lower_index, q.upper_index, q.weight, q.value),
                expected,
                "rule {rule}"
            );
            assert!(check_quantile(&ends, &q).unwrap());
            assert_eq!(Quantile::read(&q.bytes()).unwrap(), q);
        }
        let overflow = Err(Error::Overflow {
            operation: QUANTILE,
        });
        let tiny = Rational::new(1, i128::MAX).unwrap();
        assert_eq!(quantile(&ends, &tiny, 9), overflow);
        let close = [
            Rational::new(1, i128::MAX).unwrap(),
            Rational::new(1, i128::MAX - 2).unwrap(),
        ];
        assert_eq!(quantile(&close, &r("1/2"), 2), overflow);
        // Zero, and the largest count a slice of these gives, change nothing.
        assert_eq!(values(&whole(&[0, 0, 0]), "1/2"), ["0"; 9]);
    }

    #[test]
    fn a_value_fits_or_overflows_and_the_inner_budget_is_never_spent() {
        // Two values and a p whose parts lie within 4 of 2^127, from a fixed walk.
        let mut state = 0x9e37_79b9_7f4a_7c15_u64;
        let mut step = || {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 33) as i128 % 4
        };
        let (mut fitted, mut refused) = (0, 0);
        for _ in 0..200 {
            let near = |offset: i128| i128::MAX - offset;
            let a = Rational::new(near(step()), near(step())).unwrap();
            let b = Rational::new(near(step()), near(step())).unwrap();
            let (low, high) = if a <= b { (a, b) } else { (b, a) };
            let p = Rational::new(near(step()) / 2, near(0)).unwrap();
            for rule in 1..=RULES {
                match quantile(&[low, high], &p, rule) {
                    Ok(q) => {
                        fitted += 1;
                        assert!(check_quantile(&[high, low], &q).unwrap());
                    }
                    Err(e) => {
                        refused += 1;
                        assert_eq!(
                            e,
                            Error::Overflow {
                                operation: QUANTILE
                            }
                        );
                    }
                }
            }
        }
        assert!(
            fitted > 0 && refused > 0,
            "{fitted} fitted, {refused} refused"
        );
    }

    #[test]
    fn quantile_refuses_in_one_order() {
        let sample = whole(&[1, 2]);
        domain(quantile(&sample, &r("1/2"), 0), QUANTILE);
        domain(quantile(&sample, &r("1/2"), 10), QUANTILE);
        domain(quantile(&sample, &r("-1/2"), 7), QUANTILE);
        domain(quantile(&sample, &r("3/2"), 7), QUANTILE);
        domain(quantile(&[], &r("1/2"), 7), QUANTILE);
        domain(quantile(&whole(&[2, 1]), &r("1/2"), 7), QUANTILE);
        let reason = |e: Result<Quantile, Error>| match e {
            Err(Error::OutsideDomain { reason, .. }) => reason,
            other => panic!("{other:?}"),
        };
        // The rule before p, p before the empty sample, the empty sample before its order.
        assert!(reason(quantile(&[], &r("3/2"), 0)).starts_with("a rule"));
        assert!(reason(quantile(&[], &r("3/2"), 7)).starts_with("p lies"));
        assert!(reason(quantile(&[], &r("1/2"), 7)).contains("empty"));
        assert!(
            reason(quantile(&whole(&[3, 1, 2]), &r("1/2"), 7)).contains("value 1 is above value 2")
        );
    }

    /// Every non-decreasing sample of 1 to 5 values from −2 to 2.
    fn small_samples() -> Vec<Vec<Rational>> {
        let mut all = Vec::new();
        let mut grow = vec![Vec::<i128>::new()];
        for _ in 0..5 {
            grow = grow
                .iter()
                .flat_map(|s| {
                    (s.last().copied().unwrap_or(-2)..=2).map(move |v| {
                        let mut longer = s.clone();
                        longer.push(v);
                        longer
                    })
                })
                .collect();
            all.extend(grow.iter().map(|s| whole(s)));
        }
        all
    }

    #[test]
    fn every_small_sample_keeps_the_laws() {
        let samples = small_samples();
        assert_eq!(samples.len(), 251);
        let mut cases = 0;
        for sample in &samples {
            let n = sample.len() as i128;
            let (first, last) = (sample[0], sample[sample.len() - 1]);
            let reversed: Vec<Rational> = sample.iter().rev().copied().collect();
            for rule in 1..=RULES {
                let mut before = first;
                for k in 0..=12 {
                    let p = Rational::new(k, 12).unwrap();
                    let q = quantile(sample, &p, rule).unwrap();
                    cases += 1;
                    // Law 1: the table, with the end rule.
                    let (j, gamma) = table(n, p, rule);
                    let (lower, upper) = (j.clamp(1, n), (j + 1).clamp(1, n));
                    assert_eq!(
                        (q.lower_index as i128, q.upper_index as i128),
                        (lower, upper)
                    );
                    assert_eq!(q.weight, gamma);
                    assert_eq!(q.lower, sample[lower as usize - 1]);
                    assert_eq!(q.upper, sample[upper as usize - 1]);
                    let mixed = Rational::ONE
                        .checked_sub(&gamma)
                        .unwrap()
                        .checked_mul(&q.lower)
                        .unwrap()
                        .checked_add(&gamma.checked_mul(&q.upper).unwrap())
                        .unwrap();
                    assert_eq!(q.value, mixed);
                    // Law 2: the checker, in any order.
                    assert!(check_quantile(sample, &q).unwrap());
                    assert!(check_quantile(&reversed, &q).unwrap());
                    // Law 3: in range, the ends, never falling.
                    assert!(first <= q.value && q.value <= last);
                    assert!(before <= q.value, "{sample:?} rule {rule} p {p}");
                    before = q.value;
                    if k == 0 {
                        assert_eq!(q.value, first);
                    }
                    if k == 12 {
                        assert_eq!(q.value, last);
                    }
                    // Law 4: the three discrete rules.
                    if rule <= 3 {
                        assert!([r("0"), r("1/2"), r("1")].contains(&q.weight));
                    }
                    if rule == 1 || rule == 3 {
                        assert!(sample.contains(&q.value));
                    }
                    // Law 5: one value; a shift; a scale.
                    if sample.len() == 1 {
                        assert_eq!(q.value, first);
                    }
                    let moved: Vec<Rational> = sample
                        .iter()
                        .map(|v| {
                            v.checked_mul(&r("3/2"))
                                .unwrap()
                                .checked_add(&r("5"))
                                .unwrap()
                        })
                        .collect();
                    let expected = q
                        .value
                        .checked_mul(&r("3/2"))
                        .unwrap()
                        .checked_add(&r("5"))
                        .unwrap();
                    assert_eq!(quantile(&moved, &p, rule).unwrap().value, expected);
                }
            }
        }
        assert_eq!(cases, 29_367);
    }

    #[test]
    fn a_forged_quantile_is_refused_and_the_true_one_passes() {
        let sample = whole(&[-2, -1, -1, 1, 2]);
        let one = Rational::ONE;
        let mut forged = 0;
        for rule in 1..=RULES {
            for k in [1, 3, 5, 6, 7, 11] {
                let q = quantile(&sample, &Rational::new(k, 12).unwrap(), rule).unwrap();
                assert!(check_quantile(&sample, &q).unwrap());
                let bump = |v: Rational| v.checked_add(&one).unwrap();
                let claims = [
                    Quantile {
                        count: q.count + 1,
                        ..q.clone()
                    },
                    Quantile {
                        lower_index: q.lower_index + 1,
                        ..q.clone()
                    },
                    Quantile {
                        upper_index: q.upper_index + 1,
                        ..q.clone()
                    },
                    Quantile {
                        upper_index: q.upper_index - 1,
                        ..q.clone()
                    },
                    Quantile {
                        weight: bump(q.weight),
                        ..q.clone()
                    },
                    Quantile {
                        lower: bump(q.lower),
                        ..q.clone()
                    },
                    Quantile {
                        upper: bump(q.upper),
                        ..q.clone()
                    },
                    Quantile {
                        value: bump(q.value),
                        ..q.clone()
                    },
                ];
                for claim in claims {
                    // A place moved onto a tie of the sample is still that order statistic; the
                    // rule's own places then refuse it.
                    assert!(!check_quantile(&sample, &claim).unwrap(), "{claim:?}");
                    forged += 1;
                }
                // A changed rule or p passes only where the changed claim is itself true.
                for other in 1..=RULES {
                    let claim = Quantile {
                        rule: other,
                        ..q.clone()
                    };
                    let honest = quantile(&sample, &q.p, other).unwrap() == claim;
                    assert_eq!(check_quantile(&sample, &claim).unwrap(), honest);
                }
                let claim = Quantile {
                    p: r("1/7"),
                    ..q.clone()
                };
                let honest = quantile(&sample, &r("1/7"), rule).unwrap() == claim;
                assert_eq!(check_quantile(&sample, &claim).unwrap(), honest);
            }
        }
        assert_eq!(forged, 9 * 6 * 8);
        // A claim outside the domain is answered, not refused.
        let q = quantile(&sample, &r("1/2"), 7).unwrap();
        assert!(!check_quantile(&[], &q).unwrap());
        assert!(!check_quantile(
            &sample,
            &Quantile {
                rule: 12,
                ..q.clone()
            }
        )
        .unwrap());
        assert!(!check_quantile(
            &sample,
            &Quantile {
                rule: 0,
                ..q.clone()
            }
        )
        .unwrap());
        assert!(!check_quantile(
            &sample,
            &Quantile {
                p: r("3/2"),
                ..q.clone()
            }
        )
        .unwrap());
        assert!(!check_quantile(
            &sample,
            &Quantile {
                p: r("-1/2"),
                ..q.clone()
            }
        )
        .unwrap());
        assert!(!check_quantile(&sample[..4], &q).unwrap());
        // Indices at the ends of u64 are places no sample has.
        assert!(!check_quantile(
            &sample,
            &Quantile {
                lower_index: 0,
                ..q.clone()
            }
        )
        .unwrap());
        assert!(!check_quantile(
            &sample,
            &Quantile {
                upper_index: u64::MAX,
                ..q.clone()
            }
        )
        .unwrap());
        assert!(!check_quantile(
            &sample,
            &Quantile {
                count: u64::MAX,
                ..q
            }
        )
        .unwrap());
    }

    #[test]
    fn quantile_bytes_read_back_and_nothing_else_does() {
        let q = quantile(&whole(&[1, 2, 4, 8, 16]), &r("3/4"), 8).unwrap();
        let bytes = q.bytes();
        assert_eq!(bytes.len(), 208);
        assert_eq!(&bytes[..24], b"sample quantile 8      \n");
        assert_eq!(&bytes[24..32], &5u64.to_le_bytes());
        assert_eq!(&bytes[48..64], &3i128.to_le_bytes());
        assert_eq!(&bytes[64..80], &4i128.to_le_bytes());
        assert_eq!(Quantile::read(&bytes).unwrap(), q);
        assert_eq!(Quantile::read(&bytes).unwrap().digest(), q.digest());
        assert_eq!(q.digest(), hex(&sha256(&bytes)));
        assert_eq!(
            q.digest(),
            "f15fb5190e3a43b1d5f1d7f627d66a9b2d192682f053bf150029d9fa60d919a5"
        );
        let reading = "reading a sample quantile";
        domain(Quantile::read(&bytes[..207]), reading);
        domain(Quantile::read(&[bytes.clone(), vec![0]].concat()), reading);
        domain(Quantile::read(&[]), reading);
        for digit in *b"0: " {
            let mut other = bytes.clone();
            other[16] = digit;
            domain(Quantile::read(&other), reading);
        }
        let mut other = bytes.clone();
        other[20] = b'x';
        domain(Quantile::read(&other), reading);
        // A fraction 2/4, a denominator of 0 and one below 0.
        for (numerator, denominator) in [(2i128, 4i128), (1, 0), (-1, -2)] {
            let mut other = bytes.clone();
            other[48..64].copy_from_slice(&numerator.to_le_bytes());
            other[64..80].copy_from_slice(&denominator.to_le_bytes());
            domain(Quantile::read(&other), reading);
        }
        // The widest fields read back.
        let wide = Quantile::new(
            9,
            Rational::ONE,
            u64::MAX,
            u64::MAX,
            0,
            Rational::ZERO,
            Rational::integer(i128::MIN),
            Rational::integer(i128::MAX),
            Rational::new(i128::MIN + 1, i128::MAX).unwrap(),
        );
        assert_eq!(Quantile::read(&wide.bytes()).unwrap(), wide);
    }

    /// The chance of at least `x` in `n` at `k/grid`, in plain whole numbers: small cases only.
    fn up(n: u32, x: u32, k: i128, grid: i128) -> Rational {
        let mut sum = 0i128;
        for i in x..=n {
            let mut choose = 1i128;
            for step in 0..i128::from(i) {
                choose = choose * (i128::from(n) - step) / (step + 1);
            }
            sum += choose * k.pow(i) * (grid - k).pow(n - i);
        }
        Rational::new(sum, grid.pow(n)).unwrap()
    }

    /// The chance of at most `x`, the same way.
    fn down(n: u32, x: u32, k: i128, grid: i128) -> Rational {
        Rational::ONE.checked_sub(&up(n, x + 1, k, grid)).unwrap()
    }

    fn half(alpha: Rational) -> Rational {
        alpha.checked_mul(&r("1/2")).unwrap()
    }

    #[test]
    fn the_worked_limits() {
        let alpha = r("1/20");
        let expected = [
            (0, 0, 8, 8, "0", "1"),
            (0, 1, 8, 8, "0", "125/128"),
            (1, 1, 8, 8, "3/128", "1"),
            (0, 30, 16, 16, "0", "7583/65536"),
            (30, 30, 16, 16, "57953/65536", "1"),
            (15, 30, 16, 16, "10255/32768", "22513/32768"),
            (29, 30, 16, 16, "13563/16384", "65481/65536"),
            (3, 10, 16, 16, "4373/65536", "5345/8192"),
            (3, 10, 8, 8, "17/256", "21/32"),
            (3, 10, 1, 1, "0", "1"),
            (1, 2, 4, 4, "0", "1"),
        ];
        for (x, n, bits, reached, lower, upper) in expected {
            let limits = proportion(x, n, &alpha, bits, DEFAULT_LIMBS).unwrap();
            assert_eq!(limits.bits, reached);
            assert_eq!(
                (limits.lower, limits.upper),
                (r(lower), r(upper)),
                "{x} of {n}"
            );
            assert_eq!(
                (limits.successes, limits.trials, limits.alpha),
                (x, n, alpha)
            );
            assert!(check_proportion(&limits, DEFAULT_LIMBS).unwrap());
        }
        // The certificate of 3 of 10 at 8 bits, as a fraction.
        assert_eq!(
            up(10, 3, 17, 256),
            r("7456569716538728008535/302231454903657293676544")
        );
        assert!(up(10, 3, 17, 256) <= r("1/40") && r("1/40") < up(10, 3, 18, 256));
        // "At least", 30 of 30.
        for (share, expected) in [
            ("0", true),
            ("1/2", true),
            ("7/8", true),
            ("8/9", false),
            ("9/10", false),
            ("1", false),
        ] {
            assert_eq!(
                proportion_at_least(30, 30, &alpha, &r(share), DEFAULT_LIMBS),
                Ok(expected),
                "{share}"
            );
        }
        assert_eq!(
            proportion_at_least(0, 30, &alpha, &r("1/1000"), DEFAULT_LIMBS),
            Ok(false)
        );
        assert_eq!(proportion_at_least(0, 0, &alpha, &r("0"), 1), Ok(true));
    }

    #[test]
    fn every_small_count_keeps_the_laws() {
        let mut cases = 0;
        for alpha in [r("1/20"), r("1/10"), r("1/100")] {
            for n in 0..=8u32 {
                let mut lower_before = Rational::ZERO;
                for x in 0..=n {
                    let mut coarse: Option<Proportion> = None;
                    for bits in 1..=10u32 {
                        cases += 1;
                        let grid = 1i128 << bits;
                        let step = Rational::new(1, grid).unwrap();
                        let limits =
                            proportion(u64::from(x), u64::from(n), &alpha, bits, 8).unwrap();
                        assert_eq!(limits.bits, bits);
                        // Law 6: on the grid, and the two inequalities a side.
                        let low = limits.lower.checked_mul(&Rational::integer(grid)).unwrap();
                        let high = limits.upper.checked_mul(&Rational::integer(grid)).unwrap();
                        assert!(low.is_integer() && high.is_integer());
                        let (low, high) = (low.numerator(), high.numerator());
                        if x == 0 {
                            assert_eq!(low, 0);
                        } else {
                            assert!(up(n, x, low, grid) <= half(alpha));
                            assert!(half(alpha) < up(n, x, low + 1, grid));
                        }
                        if x == n {
                            assert_eq!(high, grid);
                        } else {
                            assert!(down(n, x, high, grid) <= half(alpha));
                            assert!(half(alpha) < down(n, x, high - 1, grid));
                        }
                        // Law 7: a finer grid lies inside the coarser, each end within its step.
                        if let Some(c) = &coarse {
                            let wide = Rational::new(2, grid).unwrap();
                            assert!(c.lower <= limits.lower && limits.upper <= c.upper);
                            assert!(limits.lower.checked_sub(&c.lower).unwrap() < wide);
                            assert!(c.upper.checked_sub(&limits.upper).unwrap() < wide);
                        }
                        // Law 7: the mirror.
                        let mirror =
                            proportion(u64::from(n - x), u64::from(n), &alpha, bits, 8).unwrap();
                        assert_eq!(
                            mirror.lower,
                            Rational::ONE.checked_sub(&limits.upper).unwrap()
                        );
                        assert_eq!(
                            mirror.upper,
                            Rational::ONE.checked_sub(&limits.lower).unwrap()
                        );
                        // Law 8: at least.
                        let at_least = |share: &Rational| {
                            proportion_at_least(u64::from(x), u64::from(n), &alpha, share, 8)
                                .unwrap()
                        };
                        assert!(at_least(&limits.lower));
                        if limits.lower < Rational::ONE {
                            assert!(!at_least(&limits.lower.checked_add(&step).unwrap()));
                        }
                        // Law 10: the checker, and each end moved one step either way.
                        assert!(check_proportion(&limits, 8).unwrap());
                        for (lower, upper) in [
                            (limits.lower.checked_add(&step), Ok(limits.upper)),
                            (limits.lower.checked_sub(&step), Ok(limits.upper)),
                            (Ok(limits.lower), limits.upper.checked_add(&step)),
                            (Ok(limits.lower), limits.upper.checked_sub(&step)),
                        ] {
                            let claim = Proportion {
                                lower: lower.unwrap(),
                                upper: upper.unwrap(),
                                ..limits.clone()
                            };
                            assert!(!check_proportion(&claim, 8).unwrap(), "{claim:?}");
                        }
                        // Off the grid: half a step.
                        let off = Proportion {
                            lower: limits.lower.checked_add(&half(step)).unwrap(),
                            ..limits.clone()
                        };
                        assert!(!check_proportion(&off, 8).unwrap());
                        if bits == 10 {
                            // Law 8: the lower end does not fall as the count rises.
                            assert!(lower_before <= limits.lower);
                            lower_before = limits.lower;
                        }
                        coarse = Some(limits);
                    }
                }
            }
        }
        assert_eq!(cases, 1_350);
    }

    #[test]
    fn a_claim_with_another_count_passes_only_where_its_inequalities_hold() {
        let alpha = r("1/20");
        let holds = |c: &Proportion| {
            let (x, n) = (c.successes as u32, c.trials as u32);
            let grid = 1i128 << c.bits;
            let at = |end: &Rational| {
                end.checked_mul(&Rational::integer(grid))
                    .unwrap()
                    .numerator()
            };
            let (low, high) = (at(&c.lower), at(&c.upper));
            x <= n
                && (if x == 0 {
                    low == 0
                } else {
                    low < grid
                        && up(n, x, low, grid) <= half(alpha)
                        && half(alpha) < up(n, x, low + 1, grid)
                })
                && (if x == n {
                    high == grid
                } else {
                    high > 0
                        && down(n, x, high, grid) <= half(alpha)
                        && half(alpha) < down(n, x, high - 1, grid)
                })
        };
        let (mut passed, mut refused) = (0, 0);
        for n in 1..=8u64 {
            for x in 0..=n {
                for bits in [1, 3, 6] {
                    let limits = proportion(x, n, &alpha, bits, 8).unwrap();
                    let mut claims = vec![
                        Proportion {
                            trials: n + 1,
                            ..limits.clone()
                        },
                        Proportion {
                            successes: x + 1,
                            ..limits.clone()
                        },
                        Proportion {
                            alpha: r("1/3"),
                            ..limits.clone()
                        },
                    ];
                    if x > 0 {
                        claims.push(Proportion {
                            successes: x - 1,
                            ..limits.clone()
                        });
                    }
                    for claim in claims {
                        let expected = if claim.alpha == alpha {
                            holds(&claim)
                        } else {
                            claim == proportion(x, n, &r("1/3"), bits, 8).unwrap()
                        };
                        assert_eq!(check_proportion(&claim, 8).unwrap(), expected, "{claim:?}");
                        if expected {
                            passed += 1
                        } else {
                            refused += 1
                        }
                    }
                }
            }
        }
        assert!(
            passed > 0 && refused > 0,
            "{passed} passed, {refused} refused"
        );
    }

    #[test]
    fn the_limits_cover_the_share_whatever_it_is() {
        let mut sums = 0;
        for alpha in [r("1/20"), r("1/10")] {
            for n in 0..=8u32 {
                let limits: Vec<Proportion> = (0..=n)
                    .map(|x| proportion(u64::from(x), u64::from(n), &alpha, 10, 8).unwrap())
                    .collect();
                for k in 0..=32i128 {
                    let share = Rational::new(k, 32).unwrap();
                    let mut covered = Rational::ZERO;
                    for (x, held) in (0..=n).zip(&limits) {
                        if held.lower <= share && share <= held.upper {
                            let exactly =
                                up(n, x, k, 32).checked_sub(&up(n, x + 1, k, 32)).unwrap();
                            covered = covered.checked_add(&exactly).unwrap();
                        }
                    }
                    assert!(
                        covered >= Rational::ONE.checked_sub(&alpha).unwrap(),
                        "{n} {share}"
                    );
                    sums += 1;
                }
            }
        }
        assert_eq!(sums, 594);
    }

    #[test]
    fn the_budget_decides_the_grid_reached_by_one_formula() {
        let alpha = r("1/20");
        fn spent<T>(budget: u32) -> Result<T, Error> {
            Err(Error::BudgetSpent { budget })
        }
        // Six limbs do levels 1 to 6 of 30 trials; three do none.
        let coarse = proportion(15, 30, &alpha, 16, 6).unwrap();
        assert_eq!(
            (coarse.bits, coarse.lower, coarse.upper),
            (6, r("5/16"), r("11/16"))
        );
        assert!(check_proportion(&coarse, 6).unwrap());
        let fine = proportion(15, 30, &alpha, 16, DEFAULT_LIMBS).unwrap();
        assert!(coarse.lower <= fine.lower && fine.upper <= coarse.upper);
        assert_eq!(proportion(15, 30, &alpha, 16, 3), spent(3));
        assert_eq!(proportion(100, 200, &alpha, 16, 1), spent(1));
        assert_eq!(proportion(15, 30, &alpha, 16, 4).unwrap().bits, 2);
        // The limbs the formula asks: 30 trials at 16 bits, 280 at 14, 1,000 at 16.
        for (n, bits, limbs) in [(30u64, 16u32, 11u32), (280, 14, 65), (1_000, 16, 253)] {
            assert!(fits(bits, n, limbs) && !fits(bits, n, limbs - 1));
        }
        assert_eq!(proportion(140, 280, &alpha, 14, 65).unwrap().bits, 14);
        assert_eq!(proportion(140, 280, &alpha, 14, 64).unwrap().bits, 13);
        // The largest counts: the formula is formed in 128 bits and never wraps.
        assert_eq!(
            proportion(0, u64::MAX, &alpha, 64, MAX_LIMBS),
            spent(MAX_LIMBS)
        );
        assert_eq!(
            proportion(u64::MAX, u64::MAX, &alpha, 64, MAX_LIMBS),
            spent(MAX_LIMBS)
        );
        let most = proportion(0, 261_952, &alpha, 1, MAX_LIMBS).unwrap();
        assert_eq!((most.bits, most.lower, most.upper), (1, r("0"), r("1/2")));
        assert_eq!(
            proportion(261_952, 261_952, &alpha, 64, MAX_LIMBS)
                .unwrap()
                .lower,
            r("1/2")
        );
        assert_eq!(
            proportion(0, 261_953, &alpha, 1, MAX_LIMBS),
            spent(MAX_LIMBS)
        );
        // No trial: nothing is compared, so one limb reaches every grid.
        let none = proportion(0, 0, &alpha, 64, 1).unwrap();
        assert_eq!((none.bits, none.lower, none.upper), (64, r("0"), r("1")));
        assert!(check_proportion(&none, 1).unwrap());
        // The single decisions answer or are spent, by the same formula.
        let tiny = Rational::new(1, i128::MAX).unwrap();
        assert_eq!(proportion_at_least(15, 30, &alpha, &tiny, 1), spent(1));
        assert_eq!(proportion_at_least(15, 30, &alpha, &tiny, 62), spent(62));
        assert_eq!(proportion_at_least(15, 30, &alpha, &tiny, 63), Ok(true));
        // A share on the grid 2^-j is decided under the budget of level j, and not under one less.
        let edge = proportion(140, 280, &alpha, 16, 60).unwrap();
        assert_eq!(edge.bits, 13);
        assert_eq!(
            proportion_at_least(140, 280, &alpha, &edge.lower, 60),
            Ok(true)
        );
        assert_eq!(
            proportion_at_least(140, 280, &alpha, &edge.lower, 59),
            spent(59)
        );
        assert_eq!(
            proportion_at_least(u64::MAX, u64::MAX, &alpha, &r("1/2"), MAX_LIMBS),
            spent(MAX_LIMBS)
        );
        assert_eq!(check_proportion(&fine, 10), spent(10));
        assert_eq!(check_proportion(&fine, 11), Ok(true));
        let far = Proportion::new(1, u64::MAX, alpha, 64, r("1/2"), r("3/4"));
        assert_eq!(check_proportion(&far, MAX_LIMBS), spent(MAX_LIMBS));
        // Every grid to the finest, at the ends of the parts of alpha.
        let finest = proportion(2, 3, &alpha, 64, DEFAULT_LIMBS).unwrap();
        assert_eq!(finest.bits, 64);
        assert!(check_proportion(&finest, DEFAULT_LIMBS).unwrap());
        for alpha in [
            Rational::new(1, i128::MAX).unwrap(),
            Rational::new(i128::MAX - 1, i128::MAX).unwrap(),
        ] {
            let limits = proportion(3, 7, &alpha, 12, DEFAULT_LIMBS).unwrap();
            assert!(check_proportion(&limits, DEFAULT_LIMBS).unwrap());
            assert!(limits.lower <= limits.upper);
        }
    }

    #[test]
    fn the_limits_refuse_in_one_order() {
        let alpha = r("1/20");
        domain(proportion(2, 1, &alpha, 16, 64), PROPORTION);
        for bad in ["0", "1", "-1/20", "3/2"] {
            domain(proportion(1, 2, &r(bad), 16, 64), PROPORTION);
            domain(
                proportion_at_least(1, 2, &r(bad), &r("1/2"), 64),
                PROPORTION,
            );
            assert_eq!(
                check_proportion(&Proportion::new(1, 2, r(bad), 1, r("0"), r("1")), 64),
                Ok(false)
            );
        }
        domain(proportion(1, 2, &alpha, 0, 64), PROPORTION);
        domain(proportion(1, 2, &alpha, 65, 64), PROPORTION);
        domain(proportion(1, 2, &alpha, 16, 0), "wide budget");
        domain(proportion(1, 2, &alpha, 16, MAX_LIMBS + 1), "wide budget");
        domain(proportion_at_least(1, 2, &alpha, &r("3/2"), 64), PROPORTION);
        domain(
            proportion_at_least(1, 2, &alpha, &r("-1/2"), 64),
            PROPORTION,
        );
        domain(proportion_at_least(2, 1, &alpha, &r("1/2"), 64), PROPORTION);
        domain(
            proportion_at_least(1, 2, &alpha, &r("1/2"), 0),
            "wide budget",
        );
        domain(
            proportion_at_least(1, 2, &alpha, &r("0"), MAX_LIMBS + 1),
            "wide budget",
        );
        let reason = |e: Result<Proportion, Error>| match e {
            Err(Error::OutsideDomain { reason, .. }) => reason,
            other => panic!("{other:?}"),
        };
        // Successes above trials, then alpha, then bits, then the budget, then the level.
        assert!(reason(proportion(2, 1, &r("0"), 0, 0)).contains("successes"));
        assert!(reason(proportion(1, 2, &r("0"), 0, 0)).starts_with("alpha"));
        assert!(reason(proportion(1, 2, &alpha, 0, 0)).starts_with("a grid"));
        domain(proportion(100, 200, &alpha, 16, 0), "wide budget");
        let share = |e: Result<bool, Error>| match e {
            Err(Error::OutsideDomain { reason, .. }) => reason,
            other => panic!("{other:?}"),
        };
        assert!(share(proportion_at_least(2, 1, &r("0"), &r("3/2"), 0)).contains("successes"));
        assert!(share(proportion_at_least(1, 2, &r("0"), &r("3/2"), 0)).starts_with("alpha"));
        assert!(share(proportion_at_least(1, 2, &alpha, &r("3/2"), 0)).starts_with("a share"));
        // The checker: the budget first, an Err; then the domain, an answer.
        let outside = Proportion::new(2, 1, alpha, 70, r("3/2"), r("-1"));
        domain(check_proportion(&outside, 0), "wide budget");
        assert_eq!(check_proportion(&outside, 1), Ok(false));
        assert_eq!(
            check_proportion(&Proportion::new(1, 2, alpha, 65, r("0"), r("1")), 1),
            Ok(false)
        );
        assert_eq!(
            check_proportion(&Proportion::new(1, 2, alpha, 2, r("-1/4"), r("1")), 1),
            Ok(false)
        );
        assert_eq!(
            check_proportion(&Proportion::new(1, 2, alpha, 2, r("0"), r("5/4")), 1),
            Ok(false)
        );
        assert_eq!(
            check_proportion(&Proportion::new(1, 2, alpha, 2, r("1/8"), r("1")), 1),
            Ok(false)
        );
        assert_eq!(
            check_proportion(&Proportion::new(1, 2, alpha, 2, r("1/3"), r("1")), 1),
            Ok(false)
        );
    }

    #[test]
    fn a_claim_on_the_grid_of_zero_and_one_passes_only_as_the_whole_range() {
        let alpha = r("1/20");
        for n in 0..=3u64 {
            for x in 0..=n {
                for (lower, upper) in [("0", "1"), ("0", "0"), ("1", "1"), ("1", "0")] {
                    let claim = Proportion::new(x, n, alpha, 0, r(lower), r(upper));
                    // One limb is enough: nothing is summed on this grid.
                    assert_eq!(
                        check_proportion(&claim, 1),
                        Ok((lower, upper) == ("0", "1")),
                        "{claim:?}"
                    );
                    assert_eq!(Proportion::read(&claim.bytes()).unwrap(), claim);
                }
            }
        }
    }

    #[test]
    fn proportion_bytes_read_back_and_nothing_else_does() {
        let limits = proportion(3, 10, &r("1/20"), 8, DEFAULT_LIMBS).unwrap();
        let bytes = limits.bytes();
        assert_eq!(bytes.len(), 136);
        assert_eq!(&bytes[..24], b"sample proportion 8    \n");
        assert_eq!(&bytes[24..32], &3u64.to_le_bytes());
        assert_eq!(&bytes[32..40], &10u64.to_le_bytes());
        assert_eq!(&bytes[40..56], &1i128.to_le_bytes());
        assert_eq!(&bytes[56..72], &20i128.to_le_bytes());
        assert_eq!(Proportion::read(&bytes).unwrap(), limits);
        assert_eq!(limits.digest(), hex(&sha256(&bytes)));
        assert_eq!(
            limits.digest(),
            "e202f61648aeaecfa1feaa2db3fe0cb393e24897a6e50ac7cb148476cb501f2f"
        );
        let reading = "reading a sample proportion";
        domain(Proportion::read(&bytes[..135]), reading);
        domain(
            Proportion::read(&[bytes.clone(), vec![0]].concat()),
            reading,
        );
        domain(Proportion::read(&[]), reading);
        for line in [
            &b"sample proportion 65   \n"[..],
            b"sample proportion 08   \n",
            b"sample proportion +8   \n",
            b"sample proportion      \n",
            b"sample proportion 8\n    ",
            b"sample quantile 8      \n",
            b"sample proportion 8     ",
        ] {
            let mut other = bytes.clone();
            other[..24].copy_from_slice(line);
            domain(Proportion::read(&other), reading);
        }
        for (numerator, denominator) in [(2i128, 40i128), (1, 0), (-1, -20)] {
            let mut other = bytes.clone();
            other[40..56].copy_from_slice(&numerator.to_le_bytes());
            other[56..72].copy_from_slice(&denominator.to_le_bytes());
            domain(Proportion::read(&other), reading);
        }
        let wide = Proportion::new(
            u64::MAX,
            0,
            r("7/5"),
            64,
            Rational::integer(i128::MIN),
            Rational::integer(i128::MAX),
        );
        assert_eq!(Proportion::read(&wide.bytes()).unwrap(), wide);
        // A claim whose bits no line of 24 bytes holds is written, and is not read back.
        let long = Proportion::new(1, 2, r("1/20"), u32::MAX, r("0"), r("1"));
        domain(Proportion::read(&long.bytes()), reading);
    }
}
