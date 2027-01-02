//! `pick`: a decision that can say nothing, or these tie; whole seats from claims, a tie as the set of fair answers.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - PICK-DECIDE a decision that can say nothing, or these tie: [`Rule`], [`Decision`], [`Verdict`], [`decide`], [`verify_decision`], [`MAX_OPTIONS`], implemented
//! - PICK-APPORTION whole seats from claims, a tie as the set of fair answers: [`Method`], [`Shares`], [`apportion`], [`verify_shares`], [`MAX_CLAIMS`], [`MAX_SEATS`], [`MAX_TOTAL`], implemented
//!
//! Choosing and sharing out, by exact comparison. Neither ever breaks a tie: a decision names
//! every option within the margin of the best, and an apportionment that a tie leaves open is
//! given as the whole set of its fair answers. The caller applies its own declared rule.
//!
//! **A decision.** With `b` the largest score, the floor of a [`Rule`] passes when `b` is more
//! than `above` and at least `at_least`, each where given. Where it passes, the tied options are
//! those within `margin` of `b`, and the gap is `b` less the largest score outside them. One
//! tied option is a choice: it leads every other by more than the margin, the comparison of
//! [`crate::ground::net::decide_or_abstain`].
//!
//! **An apportionment.** The claims are scaled to whole numbers `c` with sum `C`. A claim's
//! quota is `c · seats / C`, with floor `f` and remainder `r = c · seats mod C`. A seat vector
//! `a` with sum `seats` is a fair answer
//!
//! - by largest remainders ([`Method::Hamilton`]) when every `a` is `f` or `f + 1` and no claim
//!   rounded down has a larger remainder than one rounded up;
//! - by a divisor method when the largest `c / D(a)` is no more than the smallest `c / D(a − 1)`
//!   over the claims that hold a seat, with `D(k) = k + 1` for [`Method::Jefferson`],
//!   `D(k) = k + 1/2` for [`Method::Webster`], `D(k) = k` for [`Method::Adams`],
//!   `D(k) = 2k(k + 1)/(2k + 1)` for [`Method::Dean`] and `D(k) = √(k(k + 1))` for
//!   [`Method::Huntington`], as Balinski and Young give them: some one divisor rounds every claim
//!   to its seats, down, at one half, up, at the harmonic mean and at the geometric mean of `k`
//!   and `k + 1`.
//!
//! Where `D(0)` is 0, the last three, a claim above 0 with no seat stands above every finite
//! value, and of two such the larger claim first, by their convention that `p > q` implies
//! `p/0 > q/0`; a claim of 0 stands at 0. The geometric mean is compared by squares, and every
//! comparison is exact, past 128 bits where it must be.
//!
//! [`Shares`] stands for the set of all fair answers: the seats every one of them gives, the
//! claims that tie, and how many seats are left open among them.

use crate::ground::num::Rational;
use crate::ground::text::{hex, sha256};
use crate::ground::wide::WideInteger;
use crate::Error;
use std::cmp::Ordering;
use std::collections::BinaryHeap;

/// The most options one decision reads: 2²⁰.
pub const MAX_OPTIONS: usize = 1 << 20;
/// The most claims one apportionment reads: 2¹⁶.
pub const MAX_CLAIMS: usize = 1 << 16;
/// The most seats one apportionment shares out: 2²⁰.
pub const MAX_SEATS: u64 = 1 << 20;
/// The bound, 2¹⁰⁰, on the least common denominator of the claims and on the sum of the claims
/// once scaled by it to whole numbers. Under it no comparison of an apportionment can overflow.
pub const MAX_TOTAL: i128 = 1 << 100;

const DECISION: &str = "a decision";
const APPORTIONMENT: &str = "an apportionment";

fn outside(operation: &'static str, reason: String) -> Error {
    Error::OutsideDomain { operation, reason }
}

/// A fraction, or `none`.
fn or_none(r: Option<&Rational>) -> String {
    r.map_or_else(|| "none".into(), Rational::to_string)
}

/// Items joined by one space, or `none` when there are none.
fn joined<T: ToString>(items: &[T]) -> String {
    if items.is_empty() {
        return "none".into();
    }
    let words: Vec<String> = items.iter().map(T::to_string).collect();
    words.join(" ")
}

/// Whether indices rise strictly and each is below `limit`.
fn rising_below(indices: &[usize], limit: usize) -> bool {
    indices.windows(2).all(|w| w[0] < w[1]) && indices.last().is_none_or(|i| *i < limit)
}

/// The rule of a decision: a floor the best score must pass, and the margin within which options
/// tie. It is part of a decision's identity, so a [`Decision`] carries it.
///
/// The floor passes when the best score is more than `above` and at least `at_least`, each where
/// given.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::pick::Rule;
/// let rule = Rule::new(Some(Rational::ZERO), None, Rational::new(1, 2)?)?;
/// assert_eq!(rule.text(), "pick-rule\nabove 0\nat-least none\nmargin 1/2\n");
/// assert_eq!(rule.above(), Some(&Rational::ZERO));
/// assert_eq!(rule.at_least(), None);
/// // A negative margin is refused.
/// assert!(Rule::new(None, None, Rational::integer(-1)).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Rule {
    above: Option<Rational>,
    at_least: Option<Rational>,
    margin: Rational,
}

impl Rule {
    /// A rule with these floors and this margin. Refused with `OutsideDomain` for a negative
    /// margin.
    pub fn new(
        above: Option<Rational>,
        at_least: Option<Rational>,
        margin: Rational,
    ) -> Result<Self, Error> {
        if margin < Rational::ZERO {
            return Err(outside(
                DECISION,
                format!("a margin of {margin}; a margin is at least 0"),
            ));
        }
        Ok(Self {
            above,
            at_least,
            margin,
        })
    }

    /// The score the best must be more than, where one is set.
    pub fn above(&self) -> Option<&Rational> {
        self.above.as_ref()
    }

    /// The score the best must reach, where one is set.
    pub fn at_least(&self) -> Option<&Rational> {
        self.at_least.as_ref()
    }

    /// The margin: an option ties when the best leads it by no more than this.
    pub fn margin(&self) -> &Rational {
        &self.margin
    }

    /// Its text: the line `pick-rule`, then `above`, `at-least` and `margin`, an absent floor as
    /// `none`.
    pub fn text(&self) -> String {
        format!("pick-rule\n{}", self.lines())
    }

    /// Its bytes: its text, UTF-8.
    pub fn bytes(&self) -> Vec<u8> {
        self.text().into_bytes()
    }

    /// The SHA-256 of [`Self::bytes`], in lower-case hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }

    fn lines(&self) -> String {
        format!(
            "above {}\nat-least {}\nmargin {}\n",
            or_none(self.above.as_ref()),
            or_none(self.at_least.as_ref()),
            self.margin
        )
    }
}

/// What a decision says: nothing, one option, or these tie.
///
/// # Example
///
/// ```
/// use fastwsp::ground::pick::Verdict;
/// assert_eq!(Verdict::Nothing.as_str(), "nothing");
/// assert_eq!(Verdict::Chosen.as_str(), "chosen");
/// assert_eq!(Verdict::Tied.as_str(), "tied");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Verdict {
    /// No option: there was none, or the best did not pass the floor.
    Nothing,
    /// One option, which leads every other by more than the margin.
    Chosen,
    /// Two or more options within the margin of the best.
    Tied,
}

impl Verdict {
    /// Its word: `nothing`, `chosen` or `tied`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Nothing => "nothing",
            Self::Chosen => "chosen",
            Self::Tied => "tied",
        }
    }
}

/// A decision over scored options, and its own certificate: the rule, how many options there
/// were, the best score, the options that tie for it, and the gap to the best of the rest.
/// [`verify_decision`] checks one against the scores alone.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::pick::{decide, Decision, Rule, Verdict};
/// let r = Rational::integer;
/// let rule = Rule::new(None, None, r(1))?;
/// let d = decide(&[r(10), r(9), r(7)], &rule)?;
/// assert_eq!((d.options(), d.best(), d.tied(), d.gap()), (3, Some(&r(10)), &[0, 1][..], Some(&r(3))));
/// assert_eq!((d.verdict(), d.choice(), d.rule()), (Verdict::Tied, None, &rule));
/// assert_eq!(d, Decision::new(rule, 3, Some(r(10)), vec![0, 1], Some(r(3)))?);
/// assert!(d.text().ends_with("options 3\nbest 10\nverdict tied\ntied 0 1\ngap 3\n"));
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Decision {
    rule: Rule,
    options: usize,
    best: Option<Rational>,
    tied: Vec<usize>,
    gap: Option<Rational>,
}

impl Decision {
    /// A decision with these parts, as a certificate to be checked. Refused with `OutsideDomain`
    /// for more than [`MAX_OPTIONS`] options; a `tied` that does not rise strictly or names an
    /// option that is not there; a `best` without options, or options without a `best`; and a
    /// `gap` where nothing is tied.
    pub fn new(
        rule: Rule,
        options: usize,
        best: Option<Rational>,
        tied: Vec<usize>,
        gap: Option<Rational>,
    ) -> Result<Self, Error> {
        if options > MAX_OPTIONS {
            return Err(outside(
                DECISION,
                format!("{options} options; at most {MAX_OPTIONS} are read"),
            ));
        }
        if !rising_below(&tied, options) {
            return Err(outside(
                DECISION,
                format!("the tied options do not rise strictly below {options}"),
            ));
        }
        if best.is_some() != (options > 0) {
            return Err(outside(
                DECISION,
                "a best score is given exactly when there are options".into(),
            ));
        }
        if tied.is_empty() && gap.is_some() {
            return Err(outside(
                DECISION,
                "a gap is given only where an option is tied".into(),
            ));
        }
        Ok(Self {
            rule,
            options,
            best,
            tied,
            gap,
        })
    }

    /// The rule it was made under.
    pub fn rule(&self) -> &Rule {
        &self.rule
    }

    /// How many options were scored.
    pub fn options(&self) -> usize {
        self.options
    }

    /// The largest score, or `None` where there was no option.
    pub fn best(&self) -> Option<&Rational> {
        self.best.as_ref()
    }

    /// The options within the margin of the best, in increasing order; empty where the floor
    /// fails.
    pub fn tied(&self) -> &[usize] {
        &self.tied
    }

    /// The best score less the largest score outside the tied options, or `None` where there is
    /// no such score.
    pub fn gap(&self) -> Option<&Rational> {
        self.gap.as_ref()
    }

    /// Nothing where no option is tied, chosen for one, tied for two or more.
    pub fn verdict(&self) -> Verdict {
        match self.tied.len() {
            0 => Verdict::Nothing,
            1 => Verdict::Chosen,
            _ => Verdict::Tied,
        }
    }

    /// The one option, exactly when one alone is tied.
    pub fn choice(&self) -> Option<usize> {
        match self.tied.as_slice() {
            [i] => Some(*i),
            _ => None,
        }
    }

    /// Its text: the line `pick-decision`, the rule's three lines, then `options`, `best`,
    /// `verdict`, `tied` and `gap`, an absent value or an empty list as `none`.
    pub fn text(&self) -> String {
        format!(
            "pick-decision\n{}options {}\nbest {}\nverdict {}\ntied {}\ngap {}\n",
            self.rule.lines(),
            self.options,
            or_none(self.best.as_ref()),
            self.verdict().as_str(),
            joined(&self.tied),
            or_none(self.gap.as_ref())
        )
    }

    /// Its bytes: its text, UTF-8.
    pub fn bytes(&self) -> Vec<u8> {
        self.text().into_bytes()
    }

    /// The SHA-256 of [`Self::bytes`], in lower-case hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }
}

/// The decision over `scores` under `rule`: nothing, one option, or the options that tie.
///
/// With `b` the largest score: where there is no option, or `b` does not pass the rule's floor,
/// nothing is tied. Otherwise the tied options are exactly those `b` leads by no more than the
/// margin, and the gap is `b` less the largest score outside them, which is more than the margin.
/// It never picks among the tied. Raising the margin never removes an option from the tied.
///
/// The scores are read three times and never copied; beyond them it holds `8 t + 256` bytes at
/// most for `t` tied options.
///
/// Refused with `OutsideDomain` for more than [`MAX_OPTIONS`] scores, and with `Overflow` where
/// the best less the margin (asked only for a margin that is not 0) or the best less the largest
/// score outside the tied does not fit, as [`Rational::checked_sub`] refuses it.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::pick::{decide, verify_decision, Rule, Verdict};
/// let r = Rational::integer;
/// let plain = Rule::new(None, None, Rational::ZERO)?;
/// // Two options share the best score: they tie, and neither is picked.
/// let d = decide(&[r(3), r(5), r(5), r(1)], &plain)?;
/// assert_eq!((d.verdict(), d.tied(), d.choice()), (Verdict::Tied, &[1, 2][..], None));
/// assert_eq!(d.gap(), Some(&r(2)));
/// // One option leads: it is chosen.
/// let d = decide(&[Rational::new(1, 2)?, Rational::new(1, 3)?], &plain)?;
/// assert_eq!((d.choice(), d.gap()), (Some(0), Some(&Rational::new(1, 6)?)));
/// // The best must be more than 0: nothing.
/// let floor = Rule::new(Some(r(0)), None, Rational::ZERO)?;
/// let d = decide(&[r(0), r(0)], &floor)?;
/// assert_eq!((d.verdict(), d.best()), (Verdict::Nothing, Some(&r(0))));
/// assert!(verify_decision(&[r(0), r(0)], &d)?.is_empty());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn decide(scores: &[Rational], rule: &Rule) -> Result<Decision, Error> {
    if scores.len() > MAX_OPTIONS {
        return Err(outside(
            DECISION,
            format!("{} scores; at most {MAX_OPTIONS} are read", scores.len()),
        ));
    }
    let nothing = |best: Option<Rational>| Decision {
        rule: rule.clone(),
        options: scores.len(),
        best,
        tied: Vec::new(),
        gap: None,
    };
    let Some(best) = scores.iter().max().copied() else {
        return Ok(nothing(None));
    };
    let passes = rule.above.is_none_or(|a| best > a) && rule.at_least.is_none_or(|a| best >= a);
    if !passes {
        return Ok(nothing(Some(best)));
    }
    let threshold = if rule.margin == Rational::ZERO {
        best
    } else {
        best.checked_sub(&rule.margin)?
    };
    let (mut count, mut next) = (0usize, None::<Rational>);
    for s in scores {
        if *s >= threshold {
            count += 1;
        } else if next.is_none_or(|n| *s > n) {
            next = Some(*s);
        }
    }
    let gap = match next {
        Some(n) => Some(best.checked_sub(&n)?),
        None => None,
    };
    let mut tied = Vec::with_capacity(count);
    tied.extend((0..scores.len()).filter(|i| scores[*i] >= threshold));
    Ok(Decision {
        rule: rule.clone(),
        options: scores.len(),
        best: Some(best),
        tied,
        gap,
    })
}

/// The reasons `decision` is not the decision over `scores` under the rule it carries, checked
/// against the scores alone; empty when it is. It calls nothing of [`decide`].
///
/// It holds that the options are as many as the scores; that the best is the largest score; that
/// nothing is tied where the floor fails; and, where it passes, that the tied options are exactly
/// those within the margin of the best and the gap is the best less the largest score outside
/// them, absent where every option is tied.
///
/// Refused with `OutsideDomain` for more than [`MAX_OPTIONS`] scores, and with `Overflow` where
/// one of its two subtractions does not fit; on the decision [`decide`] returned it never refuses.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::pick::{decide, verify_decision, Decision, Rule};
/// let r = Rational::integer;
/// let scores = [r(3), r(5), r(5), r(1)];
/// let rule = Rule::new(None, None, Rational::ZERO)?;
/// assert!(verify_decision(&scores, &decide(&scores, &rule)?)?.is_empty());
/// // A decision that leaves a tied option out is found.
/// let forged = Decision::new(rule, 4, Some(r(5)), vec![1], Some(r(2)))?;
/// assert!(!verify_decision(&scores, &forged)?.is_empty());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn verify_decision(scores: &[Rational], decision: &Decision) -> Result<Vec<String>, Error> {
    if scores.len() > MAX_OPTIONS {
        return Err(outside(
            DECISION,
            format!("{} scores; at most {MAX_OPTIONS} are read", scores.len()),
        ));
    }
    let mut reasons = Vec::new();
    if decision.options != scores.len() {
        reasons.push(format!(
            "it counts {} options, and there are {} scores",
            decision.options,
            scores.len()
        ));
        return Ok(reasons);
    }
    let (rule, tied) = (&decision.rule, &decision.tied);
    let Some(best) = decision.best else {
        return Ok(reasons);
    };
    if scores.iter().any(|s| *s > best) {
        reasons.push(format!("a score is larger than its best, {best}"));
    }
    if !scores.contains(&best) {
        reasons.push(format!("no score equals its best, {best}"));
    }
    let floor = rule.above.is_none_or(|a| best > a) && rule.at_least.is_none_or(|a| best >= a);
    if !floor {
        if !tied.is_empty() {
            reasons.push(format!(
                "its best, {best}, fails the floor, and it ties options"
            ));
        }
        return Ok(reasons);
    }
    let threshold = if rule.margin == Rational::ZERO {
        best
    } else {
        best.checked_sub(&rule.margin)?
    };
    let (mut at, mut next) = (0, None::<Rational>);
    for (i, s) in scores.iter().enumerate() {
        let named = tied.get(at) == Some(&i);
        if named {
            at += 1;
        } else if next.is_none_or(|n| *s > n) {
            next = Some(*s);
        }
        if named != (*s >= threshold) {
            let which = if named {
                "is tied and is not"
            } else {
                "is not tied and is"
            };
            reasons.push(format!(
                "option {i}, {s}, {which} within {} of {best}",
                rule.margin
            ));
        }
    }
    match (next, decision.gap) {
        (None, None) => {}
        (Some(n), Some(gap)) => {
            let lead = best.checked_sub(&n)?;
            if lead != gap {
                reasons.push(format!(
                    "its gap is {gap}, and the best leads the rest by {lead}"
                ));
            }
        }
        (Some(_), None) => reasons.push("an option is not tied, and it gives no gap".into()),
        (None, Some(gap)) => reasons.push(format!("every option is tied, and its gap is {gap}")),
    }
    Ok(reasons)
}

/// How whole seats are shared out by claims.
///
/// # Example
///
/// ```
/// use fastwsp::ground::pick::Method;
/// let words = ["hamilton", "jefferson", "webster", "adams", "dean", "huntington"];
/// assert_eq!(Method::ALL.map(Method::as_str), words);
/// assert_eq!(Method::read("webster")?, Method::Webster);
/// assert!(Method::read("Webster").is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Method {
    /// Largest remainders: each claim the whole part of its quota, then one more seat to each of
    /// the largest remainders.
    Hamilton,
    /// The divisor method that rounds every quotient down.
    Jefferson,
    /// The divisor method that rounds every quotient at one half.
    Webster,
    /// The divisor method of smallest divisors, `D(k) = k`, which rounds every quotient up, so
    /// that no claim holds two seats while a claim above 0 holds none.
    Adams,
    /// The divisor method of the harmonic mean, `D(k) = 2k(k + 1)/(2k + 1)`.
    Dean,
    /// The divisor method of equal proportions, the geometric mean, `D(k) = √(k(k + 1))`,
    /// compared exactly by squares.
    Huntington,
}

impl crate::Choice for Method {
    const OPERATION: &'static str = APPORTIONMENT;
    const ALL: &'static [Self] = &Self::ALL;
    const WORDS: &'static [&'static str] = &[
        "hamilton",
        "jefferson",
        "webster",
        "adams",
        "dean",
        "huntington",
    ];

    fn read(word: &str) -> Result<Self, crate::Error> {
        Method::read(word)
    }
}

/// The budget of the wide comparison, in limbs: the product of any three `i128` factors needs
/// fewer than 384 bits, so no product it forms can pass it.
const WIDE_LIMBS: u32 = 6;

/// The order of `x₀ x₁ x₂` against `y₀ y₁ y₂`, every factor at least 0: in `i128` where both
/// products fit, and as [`WideInteger`]s where either does not.
fn products(x: [i128; 3], y: [i128; 3]) -> Ordering {
    let small = |f: [i128; 3]| f[0].checked_mul(f[1])?.checked_mul(f[2]);
    if let (Some(p), Some(q)) = (small(x), small(y)) {
        return p.cmp(&q);
    }
    let wide = |f: [i128; 3]| {
        let w = |v: i128| WideInteger::new(v, WIDE_LIMBS);
        let product = w(f[0]).and_then(|p| p.checked_mul(&w(f[1])?));
        let product = product.and_then(|p| p.checked_mul(&w(f[2])?));
        product.expect("three factors below 2¹²⁷ make fewer than 384 bits")
    };
    wide(x).cmp(&wide(y))
}

impl Method {
    /// Every method, in declaration order.
    pub const ALL: [Method; 6] = [
        Self::Hamilton,
        Self::Jefferson,
        Self::Webster,
        Self::Adams,
        Self::Dean,
        Self::Huntington,
    ];

    /// Its word: `hamilton`, `jefferson`, `webster`, `adams`, `dean` or `huntington`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Hamilton => "hamilton",
            Self::Jefferson => "jefferson",
            Self::Webster => "webster",
            Self::Adams => "adams",
            Self::Dean => "dean",
            Self::Huntington => "huntington",
        }
    }

    /// The method a word names. Refused with `OutsideDomain` for any other word.
    pub fn read(word: &str) -> Result<Self, Error> {
        Self::ALL
            .into_iter()
            .find(|m| m.as_str() == word)
            .ok_or_else(|| {
                outside(
                    APPORTIONMENT,
                    format!(
                        "{word:?} is not a method: hamilton, jefferson, webster, adams, dean or huntington"
                    ),
                )
            })
    }

    /// Twice the signpost after `k` seats: `2k + 2` rounds down, `2k + 1` rounds at one half.
    const fn signpost(self, k: u64) -> i128 {
        2 * k as i128 + if matches!(self, Self::Webster) { 1 } else { 2 }
    }

    /// The order of the bid of a claim `a` holding `j` seats against that of a claim `b` holding
    /// `k`, `a / D(j)` against `b / D(k)`, by cross-multiplying whole numbers: no quotient and no
    /// root is taken. Where `D(0)` is 0 a bid with no seat stands above every other, and of two
    /// such the larger claim's first.
    fn compare_bids(self, a: i128, j: u64, b: i128, k: u64) -> Ordering {
        let (x, y) = (i128::from(j), i128::from(k));
        match self {
            Self::Adams | Self::Dean | Self::Huntington if j == 0 || k == 0 => {
                let first = (j == 0).cmp(&(k == 0));
                first.then(if j == 0 { a.cmp(&b) } else { Ordering::Equal })
            }
            Self::Adams => (a * y).cmp(&(b * x)),
            Self::Dean => products([a, 2 * x + 1, y * (y + 1)], [b, 2 * y + 1, x * (x + 1)]),
            Self::Huntington => products([a, a, y * (y + 1)], [b, b, x * (x + 1)]),
            Self::Hamilton | Self::Jefferson | Self::Webster => {
                (a * self.signpost(k)).cmp(&(b * self.signpost(j)))
            }
        }
    }
}

/// The fair answers of an apportionment, as one value: the seats every fair answer gives each
/// claim (`sure`), the claims that tie (`tied`), and how many seats are left open among them
/// (`open`). It stands for `sure` plus one seat for each claim of any `open` of the tied.
/// Where nothing ties there is one answer, [`Self::only`]. [`verify_shares`] checks one against
/// the claims alone.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::pick::{apportion, Method, Shares};
/// let claims = [Rational::integer(2), Rational::integer(1)];
/// // Rounding down, the second seat is as fairly the first claim's as the second's.
/// let s = apportion(&claims, 2, Method::Jefferson)?;
/// assert_eq!((s.method(), s.seats(), s.sure(), s.tied(), s.open()), (Method::Jefferson, 2, &[1, 0][..], &[0, 1][..], 1));
/// assert_eq!(s, Shares::new(Method::Jefferson, 2, vec![1, 0], vec![0, 1], 1)?);
/// assert_eq!(s.only(), None);
/// assert_eq!((s.answer(&[0])?, s.answer(&[1])?), (vec![2, 0], vec![1, 1]));
/// assert!(s.contains(&[1, 1]) && !s.contains(&[0, 2]));
/// assert_eq!(s.text(), "pick-shares\nmethod jefferson\nseats 2\nsure 1 0\ntied 0 1\nopen 1\n");
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Shares {
    method: Method,
    seats: u64,
    sure: Vec<u64>,
    tied: Vec<usize>,
    open: u64,
}

impl Shares {
    /// Shares with these parts, as a certificate to be checked. Refused with `OutsideDomain` for
    /// more than [`MAX_CLAIMS`] counts; more than [`MAX_SEATS`] seats; a count above `seats`; a
    /// `tied` that does not rise strictly or names a claim that is not there; and an `open` that
    /// is neither 0 with nothing tied nor at least 1 and less than the number tied.
    pub fn new(
        method: Method,
        seats: u64,
        sure: Vec<u64>,
        tied: Vec<usize>,
        open: u64,
    ) -> Result<Self, Error> {
        let refuse = |reason: String| Err(outside(APPORTIONMENT, reason));
        if sure.len() > MAX_CLAIMS {
            return refuse(format!(
                "{} claims; at most {MAX_CLAIMS} are read",
                sure.len()
            ));
        }
        if seats > MAX_SEATS {
            return refuse(format!("{seats} seats; at most {MAX_SEATS} are shared out"));
        }
        if let Some(most) = sure.iter().find(|a| **a > seats) {
            return refuse(format!("a claim holds {most} of {seats} seats"));
        }
        if !rising_below(&tied, sure.len()) {
            return refuse(format!(
                "the tied claims do not rise strictly below {}",
                sure.len()
            ));
        }
        let whole = tied.is_empty() && open == 0;
        if !whole && !(open >= 1 && open < tied.len() as u64) {
            return refuse(format!(
                "{open} seats open among {} tied claims",
                tied.len()
            ));
        }
        Ok(Self {
            method,
            seats,
            sure,
            tied,
            open,
        })
    }

    /// The method the seats were shared by.
    pub fn method(&self) -> Method {
        self.method
    }

    /// The seats shared out.
    pub fn seats(&self) -> u64 {
        self.seats
    }

    /// The seats every fair answer gives each claim.
    pub fn sure(&self) -> &[u64] {
        &self.sure
    }

    /// The claims that tie for the open seats, in increasing order.
    pub fn tied(&self) -> &[usize] {
        &self.tied
    }

    /// The seats left open among the tied claims: 0 where nothing ties.
    pub fn open(&self) -> u64 {
        self.open
    }

    /// The one fair answer, where nothing ties.
    pub fn only(&self) -> Option<&[u64]> {
        self.tied.is_empty().then_some(&self.sure[..])
    }

    /// The fair answer that gives the open seats to the tied claims `chosen`: `sure`, and one
    /// seat more for each. Refused with `OutsideDomain` unless `chosen` rises strictly, names
    /// tied claims only and is as long as the seats left open. No count can overflow: each is at
    /// most [`MAX_SEATS`].
    pub fn answer(&self, chosen: &[usize]) -> Result<Vec<u64>, Error> {
        let rises = chosen.windows(2).all(|w| w[0] < w[1]);
        let tied = chosen.iter().all(|i| self.tied.binary_search(i).is_ok());
        if !rises || !tied || chosen.len() as u64 != self.open {
            return Err(outside(
                APPORTIONMENT,
                format!(
                    "the chosen claims are not {} of the {} tied, in increasing order",
                    self.open,
                    self.tied.len()
                ),
            ));
        }
        let mut answer = self.sure.clone();
        for i in chosen {
            answer[*i] += 1;
        }
        Ok(answer)
    }

    /// Whether `answer` is one of the fair answers: `sure`, with one seat more for exactly `open`
    /// of the tied claims. A vector of another length is not.
    pub fn contains(&self, answer: &[u64]) -> bool {
        if answer.len() != self.sure.len() {
            return false;
        }
        let (mut at, mut more) = (0, 0u64);
        for (i, (a, s)) in answer.iter().zip(&self.sure).enumerate() {
            let named = self.tied.get(at) == Some(&i);
            at += usize::from(named);
            if named && *a == s + 1 {
                more += 1;
            } else if a != s {
                return false;
            }
        }
        more == self.open
    }

    /// Its text: the line `pick-shares`, then `method`, `seats`, `sure`, `tied` and `open`, an
    /// empty list as `none`.
    pub fn text(&self) -> String {
        format!(
            "pick-shares\nmethod {}\nseats {}\nsure {}\ntied {}\nopen {}\n",
            self.method.as_str(),
            self.seats,
            joined(&self.sure),
            joined(&self.tied),
            self.open
        )
    }

    /// Its bytes: its text, UTF-8.
    pub fn bytes(&self) -> Vec<u8> {
        self.text().into_bytes()
    }

    /// The SHA-256 of [`Self::bytes`], in lower-case hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }
}

fn gcd(mut a: i128, mut b: i128) -> i128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// The claims as whole numbers over their least common denominator, and their sum; refused as
/// [`apportion`] refuses its claims.
fn scale(claims: &[Rational], seats: u64) -> Result<(Vec<i128>, i128), Error> {
    const OVER: Error = Error::Overflow {
        operation: APPORTIONMENT,
    };
    if claims.len() > MAX_CLAIMS {
        return Err(outside(
            APPORTIONMENT,
            format!("{} claims; at most {MAX_CLAIMS} are read", claims.len()),
        ));
    }
    if seats > MAX_SEATS {
        return Err(outside(
            APPORTIONMENT,
            format!("{seats} seats; at most {MAX_SEATS} are shared out"),
        ));
    }
    if let Some(c) = claims.iter().find(|c| **c < Rational::ZERO) {
        return Err(outside(
            APPORTIONMENT,
            format!("a claim of {c}; a claim is at least 0"),
        ));
    }
    let mut lcm = 1i128;
    for c in claims {
        let d = c.denominator();
        lcm = (lcm / gcd(lcm, d)).checked_mul(d).ok_or(OVER)?;
        if lcm > MAX_TOTAL {
            return Err(OVER);
        }
    }
    let (mut scaled, mut total) = (Vec::with_capacity(claims.len()), 0i128);
    for c in claims {
        let whole = c.numerator().checked_mul(lcm / c.denominator());
        let whole = whole.ok_or(OVER)?;
        total = total
            .checked_add(whole)
            .filter(|t| *t <= MAX_TOTAL)
            .ok_or(OVER)?;
        scaled.push(whole);
    }
    if total == 0 && seats > 0 {
        return Err(outside(
            APPORTIONMENT,
            format!("{seats} seats and no claim above 0"),
        ));
    }
    Ok((scaled, total))
}

/// One claim's bid for its next seat, `claim / D(count)` under its method, ordered by its value.
#[derive(PartialEq, Eq)]
struct Bid {
    claim: i128,
    count: u64,
    index: usize,
    method: Method,
}

impl Bid {
    /// By value, exactly: [`Method::compare_bids`].
    fn level(&self, o: &Self) -> Ordering {
        self.method
            .compare_bids(self.claim, self.count, o.claim, o.count)
    }
}

impl Ord for Bid {
    fn cmp(&self, o: &Self) -> Ordering {
        self.level(o).then(o.index.cmp(&self.index))
    }
}

impl PartialOrd for Bid {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

/// `seats` whole seats shared out by `claims` under `method`, as the set of every fair answer.
///
/// The value is exact and never breaks a tie. Where one answer is fair, it is [`Shares::only`].
/// Where several are, they are `sure` plus one seat for each claim of any `open` of the `tied`,
/// and exactly those. A claim of 0 gets no seat; where every quota is whole each method gives the
/// quotas; multiplying every claim by one positive fraction changes nothing. Under every divisor
/// method a claim never loses a seat when a seat is added, where both answers are single; under
/// [`Method::Hamilton`] it can. Under [`Method::Adams`], [`Method::Dean`] and
/// [`Method::Huntington`] no claim holds two seats while a claim above 0 holds none, and with
/// fewer seats than claims above 0 the largest take them. With no seats every claim gets none.
///
/// The claims are never copied as fractions; beyond them it holds `96 n + 8 t + 256` bytes at
/// most for `n` claims and `t` tied, and the divisor methods take one heap step a seat.
///
/// Refused, in this order: with `OutsideDomain` for more than [`MAX_CLAIMS`] claims, more than
/// [`MAX_SEATS`] seats, or a negative claim; with `Overflow` where the least common denominator
/// of the claims or their scaled sum passes [`MAX_TOTAL`]; with `OutsideDomain` for seats to
/// share and no claim above 0.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::pick::{apportion, verify_shares, Method};
/// let claims: Vec<Rational> = [46000, 25100, 12210, 8350, 8340].map(Rational::integer).into();
/// let seats = |m| apportion(&claims, 21, m).map(|s| s.only().map(<[u64]>::to_vec));
/// assert_eq!(seats(Method::Hamilton)?, Some(vec![10, 5, 2, 2, 2]));
/// assert_eq!(seats(Method::Jefferson)?, Some(vec![11, 6, 2, 1, 1]));
/// assert_eq!(seats(Method::Webster)?, Some(vec![9, 5, 3, 2, 2]));
/// // One seat and two equal claims: both answers are fair, and neither is picked.
/// let one = [Rational::ONE, Rational::ONE];
/// let s = apportion(&one, 1, Method::Webster)?;
/// assert_eq!((s.sure(), s.tied(), s.open()), (&[0, 0][..], &[0, 1][..], 1));
/// assert!(verify_shares(&one, &s)?.is_empty());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn apportion(claims: &[Rational], seats: u64, method: Method) -> Result<Shares, Error> {
    let (scaled, total) = scale(claims, seats)?;
    let n = scaled.len();
    let mut sure = vec![0u64; n];
    let (mut tied, mut open) = (Vec::new(), 0u64);
    if seats == 0 {
        // Every claim gets none, and nothing is divided.
    } else if method == Method::Hamilton {
        let mut left = seats;
        let mut remainders = Vec::with_capacity(n);
        for (a, c) in sure.iter_mut().zip(&scaled) {
            let product = c * i128::from(seats);
            *a = (product / total) as u64;
            left -= *a;
            remainders.push(product % total);
        }
        if left > 0 {
            let mut order = remainders.clone();
            order.sort_unstable();
            let level = order[n - left as usize];
            let above = remainders.iter().filter(|r| **r > level).count() as u64;
            let at = remainders.iter().filter(|r| **r == level).count();
            let fits = above + at as u64 == left;
            for (a, r) in sure.iter_mut().zip(&remainders) {
                *a += u64::from(*r > level || (fits && *r == level));
            }
            if !fits {
                tied = Vec::with_capacity(at);
                tied.extend((0..n).filter(|i| remainders[*i] == level));
                open = left - above;
            }
        }
    } else {
        let mut bids = BinaryHeap::with_capacity(n);
        for (index, claim) in scaled.iter().enumerate().filter(|(_, c)| **c > 0) {
            bids.push(Bid {
                claim: *claim,
                count: 0,
                index,
                method,
            });
        }
        let (mut left, mut level) = (seats, Vec::with_capacity(n));
        while left > 0 {
            let Some(top) = bids.pop() else { break };
            level.clear();
            level.push(top.index);
            while bids.peek().is_some_and(|b| b.level(&top).is_eq()) {
                level.extend(bids.pop().map(|b| b.index));
            }
            if level.len() as u64 > left {
                level.sort_unstable();
                tied = Vec::with_capacity(level.len());
                tied.extend_from_slice(&level);
                open = left;
                break;
            }
            left -= level.len() as u64;
            for index in &level {
                sure[*index] += 1;
                bids.push(Bid {
                    claim: scaled[*index],
                    count: sure[*index],
                    index: *index,
                    method,
                });
            }
        }
    }
    Ok(Shares {
        method,
        seats,
        sure,
        tied,
        open,
    })
}

/// The reasons `shares` is not the set of fair answers for `claims`, by its own method and
/// seats, checked against the claims alone; empty when it is. It calls nothing of [`apportion`].
///
/// It holds that there is a count for each claim and that the counts and the open seats make the
/// seats; then, by largest remainders, that each count is the quota's whole part or one more,
/// that the tied claims share one remainder, and that the remainders rounded down lie strictly
/// below it and those rounded up strictly above; and by a divisor method, that the tied claims
/// bid one value for their next seat, that every other claim bids strictly less, and that every
/// seat held was won by a bid strictly greater. The strict signs are what make the value the whole
/// set: an equality would be a swap that is also fair.
///
/// Its ranks are its own: each is a pair of whole numbers compared by cross-multiplying, past 128
/// bits on 64-bit limbs of its own. Where `D(0)` is 0 a claim above 0 with no seat ranks above
/// every finite rank, the larger claim first, and a claim of 0 ranks 0 at every count, so a seat it
/// holds is one any claim above 0 bids more for.
///
/// Refused as [`apportion`] refuses the claims.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::pick::{apportion, verify_shares, Method, Shares};
/// let claims = [Rational::integer(3), Rational::integer(1)];
/// let s = apportion(&claims, 2, Method::Jefferson)?;
/// assert_eq!(s.only(), Some(&[2, 0][..]));
/// assert!(verify_shares(&claims, &s)?.is_empty());
/// // One seat each is not what rounding down gives, and the checker says so.
/// let forged = Shares::new(Method::Jefferson, 2, vec![1, 1], vec![], 0)?;
/// assert!(!verify_shares(&claims, &forged)?.is_empty());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn verify_shares(claims: &[Rational], shares: &Shares) -> Result<Vec<String>, Error> {
    /// A whole number below 2²⁵⁶ as four 64-bit limbs, least first.
    type Limbs = [u64; 4];
    /// A rank `n / d`, with `n` and `d` at least 0: with `n` 0 it is 0, and with `d` 0 and `n`
    /// above 0 it stands above every rank of a `d` above 0, ordered by `n` among its kind.
    #[derive(Clone, Copy)]
    struct Rank {
        n: Limbs,
        d: Limbs,
    }
    fn limbs(v: u128) -> Limbs {
        [v as u64, (v >> 64) as u64, 0, 0]
    }
    /// `a · b` by the schoolbook, in the eight limbs no product of two four-limb numbers passes.
    fn times(a: &Limbs, b: &Limbs) -> [u64; 8] {
        let mut out = [0u64; 8];
        for (i, x) in a.iter().enumerate() {
            let mut carry = 0u128;
            for (j, y) in b.iter().enumerate() {
                let t = u128::from(*x) * u128::from(*y) + u128::from(out[i + j]) + carry;
                out[i + j] = t as u64;
                carry = t >> 64;
            }
            out[i + 4] = carry as u64;
        }
        out
    }
    fn order(a: &Rank, b: &Rank) -> Ordering {
        let none = |x: &Limbs| x.iter().all(|l| *l == 0);
        match (none(&a.n), none(&b.n), none(&a.d), none(&b.d)) {
            (true, true, _, _) => Ordering::Equal,
            (true, false, _, _) => Ordering::Less,
            (false, true, _, _) => Ordering::Greater,
            (_, _, true, true) => a.n.iter().rev().cmp(b.n.iter().rev()),
            (_, _, true, false) => Ordering::Greater,
            (_, _, false, true) => Ordering::Less,
            _ => times(&a.n, &b.d)
                .iter()
                .rev()
                .cmp(times(&b.n, &a.d).iter().rev()),
        }
    }
    const OVER: Error = Error::Overflow {
        operation: APPORTIONMENT,
    };
    let refuse = |reason: String| Err(outside(APPORTIONMENT, reason));
    let (seats, sure, tied) = (shares.seats, &shares.sure, &shares.tied);
    if claims.len() > MAX_CLAIMS {
        return refuse(format!("{} claims; at most {MAX_CLAIMS}", claims.len()));
    }
    if seats > MAX_SEATS {
        return refuse(format!("{seats} seats; at most {MAX_SEATS}"));
    }
    if claims.iter().any(|c| c.numerator() < 0) {
        return refuse("a claim below 0".into());
    }
    // The scaling, done here again: the least common denominator, then the sum.
    let mut common = 1i128;
    for c in claims {
        let (mut a, mut b) = (common, c.denominator());
        while b != 0 {
            (a, b) = (b, a % b);
        }
        common = (c.denominator() / a).checked_mul(common).ok_or(OVER)?;
        if common > MAX_TOTAL {
            return Err(OVER);
        }
    }
    let whole = |c: &Rational| (common / c.denominator()).checked_mul(c.numerator());
    let mut total = 0i128;
    for c in claims {
        total = whole(c).and_then(|w| total.checked_add(w)).ok_or(OVER)?;
        if total > MAX_TOTAL {
            return Err(OVER);
        }
    }
    if total == 0 && seats > 0 {
        return refuse(format!("{seats} seats and no claim above 0"));
    }
    let mut reasons = Vec::new();
    if sure.len() != claims.len() {
        reasons.push(format!("{} counts for {} claims", sure.len(), claims.len()));
        return Ok(reasons);
    }
    let held = sure.iter().try_fold(shares.open, |t, a| t.checked_add(*a));
    if held != Some(seats) {
        reasons.push(format!(
            "its counts and open seats do not make {seats} seats"
        ));
    }
    if seats == 0 {
        return Ok(reasons);
    }
    // The rank of a claim `c` holding `k` seats under a divisor method, as `n / d`: `c / D(k)`
    // itself, half of it (the first two, `D(k)` doubled), twice it (the harmonic mean, the 2 of
    // `2k(k + 1)` cancelled) or its square (the geometric mean). Each orders one method's claims
    // as `c / D(k)` does.
    let rank = |c: i128, k: u64| {
        let (c, k) = (c.unsigned_abs(), u128::from(k));
        let (n, d) = match shares.method {
            Method::Jefferson => (limbs(c), limbs(2 * k + 2)),
            Method::Webster => (limbs(c), limbs(2 * k + 1)),
            Method::Adams => (limbs(c), limbs(k)),
            Method::Dean => (limbs(c * (2 * k + 1)), limbs(k * (k + 1))),
            // Hamilton has no divisor and is read apart below.
            Method::Huntington | Method::Hamilton => {
                let square = times(&limbs(c), &limbs(c));
                (
                    [square[0], square[1], square[2], square[3]],
                    limbs(k * (k + 1)),
                )
            }
        };
        Rank { n, d }
    };
    // `None` is a side with no member.
    type Value = Option<Rank>;
    let less = |a: Rank, b: Rank| order(&a, &b).is_lt();
    let same = |a: Rank, b: Rank| order(&a, &b).is_eq();
    let (mut hi, mut lo, mut level): (Value, Value, Value) = (None, None, None);
    let (mut at, mut split) = (0, false);
    for (i, c) in claims.iter().enumerate() {
        let (c, a) = (whole(c).ok_or(OVER)?, sure[i]);
        let named = tied.get(at) == Some(&i);
        at += usize::from(named);
        // What the claim would bid for one seat more, and what its last seat was won at.
        let (bid, won) = if shares.method == Method::Hamilton {
            let (product, seats) = (c * i128::from(seats), i128::from(seats));
            let floor = (product / total) as u64;
            let r = Rank {
                n: limbs((product % total).unsigned_abs()),
                d: limbs(1),
            };
            if a != floor && (named || a != floor + 1) {
                reasons.push(format!(
                    "claim {i} holds {a}, and its quota is {c} of {total} of {seats}"
                ));
            }
            (r, (a > floor).then_some(r))
        } else {
            (rank(c, a), (a > 0).then(|| rank(c, a - 1)))
        };
        if named {
            split |= level.is_some_and(|v| !same(v, bid));
            level = level.or(Some(bid));
        } else if shares.method != Method::Hamilton || won.is_none() {
            hi = hi.filter(|h| !less(*h, bid)).or(Some(bid));
        }
        if let Some(w) = won {
            lo = lo.filter(|l| !less(w, *l)).or(Some(w));
        }
    }
    if split {
        reasons.push("its tied claims do not tie: they are not at one level".into());
    }
    let below = |a: Value, b: Value| a.zip(b).is_none_or(|(a, b)| less(a, b));
    let ordered = match level {
        Some(_) => below(hi, level) && below(level, lo),
        None => below(hi, lo),
    };
    if !ordered {
        reasons.push("a seat it gives or leaves open is as fairly another claim's".into());
    }
    Ok(reasons)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(n: i128) -> Rational {
        Rational::integer(n)
    }

    fn q(n: i128, d: i128) -> Rational {
        Rational::new(n, d).unwrap()
    }

    fn rs(ns: &[i128]) -> Vec<Rational> {
        ns.iter().map(|n| r(*n)).collect()
    }

    fn rule(above: Option<i128>, at_least: Option<i128>, margin: Rational) -> Rule {
        Rule::new(above.map(r), at_least.map(r), margin).unwrap()
    }

    fn plain() -> Rule {
        rule(None, None, Rational::ZERO)
    }

    fn outside_domain<T: std::fmt::Debug>(got: Result<T, Error>) {
        assert!(matches!(got, Err(Error::OutsideDomain { .. })), "{got:?}");
    }

    fn overflow<T: std::fmt::Debug>(got: Result<T, Error>) {
        assert!(matches!(got, Err(Error::Overflow { .. })), "{got:?}");
    }

    /// The decision, checked by its checker on the way.
    fn decided(scores: &[Rational], rule: &Rule) -> Decision {
        let d = decide(scores, rule).unwrap();
        assert_eq!(verify_decision(scores, &d).unwrap(), Vec::<String>::new());
        d
    }

    /// The shares as `(sure, tied, open)`, checked by their checker on the way.
    fn shared(claims: &[Rational], seats: u64, method: Method) -> (Vec<u64>, Vec<usize>, u64) {
        let s = apportion(claims, seats, method).unwrap();
        assert_eq!(verify_shares(claims, &s).unwrap(), Vec::<String>::new());
        assert_eq!((s.method(), s.seats()), (method, seats));
        (s.sure().to_vec(), s.tied().to_vec(), s.open())
    }

    fn single(sure: &[u64]) -> (Vec<u64>, Vec<usize>, u64) {
        (sure.to_vec(), vec![], 0)
    }

    #[test]
    fn a_rule_refuses_a_negative_margin_and_writes_its_text() {
        outside_domain(Rule::new(None, None, r(-1)));
        outside_domain(Rule::new(None, None, r(i128::MIN)));
        let rule = Rule::new(Some(r(0)), None, q(1, 2)).unwrap();
        assert_eq!(
            rule.text(),
            "pick-rule\nabove 0\nat-least none\nmargin 1/2\n"
        );
        assert_eq!(rule.bytes().len(), 43);
        assert_eq!(
            rule.digest(),
            "e218b33b72963faa783f7a060f52058e807459a2e48a2cb8ec9b9f08165525a8"
        );
        assert_eq!(
            (rule.above(), rule.at_least(), rule.margin()),
            (Some(&r(0)), None, &q(1, 2))
        );
    }

    #[test]
    fn the_best_options_tie_and_the_text_is_canonical() {
        let d = decided(&rs(&[3, 5, 5, 1]), &plain());
        assert_eq!(
            (d.options(), d.best(), d.tied(), d.gap()),
            (4, Some(&r(5)), &[1, 2][..], Some(&r(2)))
        );
        assert_eq!((d.verdict(), d.choice()), (Verdict::Tied, None));
        let text = "pick-decision\nabove none\nat-least none\nmargin 0\noptions 4\nbest 5\nverdict tied\ntied 1 2\ngap 2\n";
        assert_eq!((d.text().as_str(), d.bytes().len()), (text, 93));
        assert_eq!(
            d.digest(),
            "2e7166319c7cb5a9a310ba17eefe7c9ca49e7093092d0eea1140dbb7a04a3b8f"
        );
        assert_eq!(d.rule(), &plain());
    }

    #[test]
    fn one_leader_is_chosen_and_a_failed_floor_says_nothing() {
        let d = decided(&[q(1, 2), q(1, 3)], &plain());
        assert_eq!(
            (d.best(), d.tied(), d.gap()),
            (Some(&q(1, 2)), &[0][..], Some(&q(1, 6)))
        );
        assert_eq!((d.verdict(), d.choice()), (Verdict::Chosen, Some(0)));
        // The best must be more than 0.
        let d = decided(&rs(&[0, 0]), &rule(Some(0), None, Rational::ZERO));
        assert_eq!(
            (d.best(), d.tied(), d.gap(), d.verdict()),
            (Some(&r(0)), &[][..], None, Verdict::Nothing)
        );
        // No options.
        let d = decided(&[], &plain());
        assert_eq!(
            (d.options(), d.best(), d.tied(), d.gap(), d.verdict()),
            (0, None, &[][..], None, Verdict::Nothing)
        );
        assert!(d
            .text()
            .ends_with("options 0\nbest none\nverdict nothing\ntied none\ngap none\n"));
        // At least 5 passes at 5; more than 5 does not.
        let d = decided(&rs(&[5, 2]), &rule(None, Some(5), Rational::ZERO));
        assert_eq!(
            (d.tied(), d.gap(), d.choice()),
            (&[0][..], Some(&r(3)), Some(0))
        );
        let d = decided(&rs(&[5, 2]), &rule(Some(5), None, Rational::ZERO));
        assert_eq!((d.tied(), d.verdict()), (&[][..], Verdict::Nothing));
        // A lone option leads.
        assert_eq!(decided(&rs(&[7]), &plain()).choice(), Some(0));
    }

    #[test]
    fn a_margin_ties_what_it_reaches_and_raising_it_removes_nothing() {
        let scores = rs(&[10, 9, 7]);
        let d = decided(&scores, &rule(None, None, r(1)));
        assert_eq!(
            (d.best(), d.tied(), d.gap(), d.verdict()),
            (Some(&r(10)), &[0, 1][..], Some(&r(3)), Verdict::Tied)
        );
        let mut last: Vec<usize> = vec![];
        for margin in [q(0, 1), q(1, 2), r(1), r(2), r(3), r(100)] {
            let d = decided(&scores, &rule(None, None, margin));
            assert!(last.iter().all(|i| d.tied().contains(i)), "{margin}");
            // The gap, where there is one, is more than the margin.
            assert!(d.gap().is_none_or(|g| *g > margin), "{margin}");
            // A choice leads every other by more than the margin.
            if let Some(c) = d.choice() {
                let lead = |i: usize| scores[c].checked_sub(&scores[i]).unwrap() > margin;
                assert!((0..3).filter(|i| *i != c).all(lead));
            }
            last = d.tied().to_vec();
        }
        assert_eq!(last, [0, 1, 2]);
    }

    #[test]
    fn a_decision_follows_its_options_and_a_shift_moves_the_best_alone() {
        let (scores, moved) = (rs(&[4, 9, 9, 2]), rs(&[9, 2, 4, 9]));
        let rule0 = rule(Some(3), Some(9), r(0));
        let (d, m) = (decided(&scores, &rule0), decided(&moved, &rule0));
        assert_eq!((d.tied(), m.tied()), (&[1, 2][..], &[0, 3][..]));
        assert_eq!((d.best(), d.gap()), (m.best(), m.gap()));
        // Seven more on every score and on both floors.
        let shifted = decided(&rs(&[11, 16, 16, 9]), &rule(Some(10), Some(16), r(0)));
        assert_eq!((shifted.tied(), shifted.gap()), (d.tied(), d.gap()));
        assert_eq!(shifted.best(), Some(&r(16)));
    }

    #[test]
    fn the_extreme_integers_decide_or_are_refused() {
        let (max, min) = (i128::MAX, i128::MIN);
        let d = decided(&rs(&[max, max - 1]), &plain());
        assert_eq!((d.choice(), d.gap()), (Some(0), Some(&r(1))));
        let d = decided(&rs(&[min, min]), &plain());
        assert_eq!((d.tied(), d.gap()), (&[0, 1][..], None));
        overflow(decide(&rs(&[max, min]), &plain()));
        overflow(decide(&rs(&[min]), &rule(None, None, r(1))));
        // The subtraction is the number type's own: it refuses the smallest integer taken away.
        overflow(decide(&rs(&[min + 1, min]), &plain()));
        // Where the decision is made its checker never refuses.
        let one = rule(None, None, r(1));
        assert_eq!(decided(&rs(&[max]), &one).tied(), [0]);
        assert_eq!(decided(&rs(&[max, 0]), &one).choice(), Some(0));
        assert_eq!(decided(&rs(&[0]), &plain()).best(), Some(&r(0)));
    }

    #[test]
    fn more_options_than_the_limit_are_refused_and_the_limit_is_read() {
        let scores = vec![r(1); MAX_OPTIONS + 1];
        outside_domain(decide(&scores, &plain()));
        let d = decide(&scores[..MAX_OPTIONS], &plain()).unwrap();
        assert_eq!((d.tied().len(), d.gap()), (MAX_OPTIONS, None));
        outside_domain(verify_decision(&scores, &d));
        assert!(verify_decision(&scores[..MAX_OPTIONS], &d)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn a_decision_is_refused_where_its_parts_cannot_stand() {
        let new = |options, best: Option<i128>, tied: &[usize], gap: Option<i128>| {
            Decision::new(plain(), options, best.map(r), tied.to_vec(), gap.map(r))
        };
        outside_domain(new(MAX_OPTIONS + 1, Some(1), &[], None));
        outside_domain(new(3, Some(1), &[1, 1], None));
        outside_domain(new(3, Some(1), &[2, 1], None));
        outside_domain(new(3, Some(1), &[3], None));
        outside_domain(new(0, Some(1), &[], None));
        outside_domain(new(2, None, &[], None));
        outside_domain(new(2, Some(1), &[], Some(1)));
        assert!(new(MAX_OPTIONS, Some(1), &[MAX_OPTIONS - 1], None).is_ok());
        assert!(new(0, None, &[], None).is_ok());
    }

    #[test]
    fn a_forged_decision_is_found_in_each_of_its_parts() {
        let scores = rs(&[10, 9, 7]);
        let one = rule(None, None, r(1));
        let true_one = decided(&scores, &one);
        let forged = |options, best: Option<i128>, tied: &[usize], gap: Option<i128>| {
            let d = Decision::new(one.clone(), options, best.map(r), tied.to_vec(), gap.map(r));
            let d = d.unwrap();
            assert_ne!(d, true_one);
            !verify_decision(&scores, &d).unwrap().is_empty()
        };
        assert!(forged(4, Some(10), &[0, 1], Some(3)));
        assert!(forged(2, Some(10), &[0, 1], Some(3)));
        assert!(forged(3, Some(11), &[0, 1], Some(3)));
        assert!(forged(3, Some(9), &[0, 1], Some(3)));
        assert!(forged(3, Some(10), &[0], Some(3)));
        assert!(forged(3, Some(10), &[0], Some(1)));
        assert!(forged(3, Some(10), &[0, 1, 2], None));
        assert!(forged(3, Some(10), &[0, 2], Some(3)));
        assert!(forged(3, Some(10), &[], None));
        assert!(forged(3, Some(10), &[0, 1], Some(2)));
        assert!(forged(3, Some(10), &[0, 1], None));
        // Where the floor fails, a tie is a reason.
        let floor = rule(Some(10), None, r(0));
        let d = Decision::new(floor, 3, Some(r(10)), vec![0], None).unwrap();
        assert!(!verify_decision(&scores, &d).unwrap().is_empty());
        // Every option tied, and a gap given.
        let d = Decision::new(plain(), 2, Some(r(4)), vec![0, 1], Some(r(1))).unwrap();
        assert!(!verify_decision(&rs(&[4, 4]), &d).unwrap().is_empty());
        // Options counted where there are none.
        let d = Decision::new(plain(), 1, Some(r(4)), vec![0], None).unwrap();
        assert!(!verify_decision(&[], &d).unwrap().is_empty());
    }

    #[test]
    fn a_method_reads_its_own_word_and_no_other() {
        for m in Method::ALL {
            assert_eq!(Method::read(m.as_str()).unwrap(), m);
        }
        assert_eq!(
            Method::ALL.map(Method::as_str),
            [
                "hamilton",
                "jefferson",
                "webster",
                "adams",
                "dean",
                "huntington"
            ]
        );
        for word in ["dhondt", "", "Hamilton", "webster ", "huntington_hill"] {
            let Err(Error::OutsideDomain { reason, .. }) = Method::read(word) else {
                panic!("{word:?} read");
            };
            assert_eq!(
                reason,
                format!("{word:?} is not a method: hamilton, jefferson, webster, adams, dean or huntington")
            );
        }
        assert_eq!(
            [Verdict::Nothing, Verdict::Chosen, Verdict::Tied].map(Verdict::as_str),
            ["nothing", "chosen", "tied"]
        );
    }

    #[test]
    fn largest_remainders_can_take_a_seat_away_when_one_is_added() {
        use Method::Hamilton;
        let claims = rs(&[1500, 1500, 900, 500, 500, 200]);
        assert_eq!(shared(&claims, 25, Hamilton), single(&[7, 7, 4, 3, 3, 1]));
        assert_eq!(shared(&claims, 26, Hamilton), single(&[8, 8, 5, 2, 2, 1]));
        let s = apportion(&claims, 26, Hamilton).unwrap();
        let text = "pick-shares\nmethod hamilton\nseats 26\nsure 8 8 5 2 2 1\ntied none\nopen 0\n";
        assert_eq!((s.text().as_str(), s.bytes().len()), (text, 71));
        assert_eq!(
            s.digest(),
            "008d33182af5fcf95dc808bbc1d3581586ae36fb60ee851917d3a86878c65dd7"
        );
        let claims = rs(&[47000, 16000, 15800, 12000, 6100, 3100]);
        assert_eq!(shared(&claims, 11, Hamilton), single(&[5, 2, 2, 1, 1, 0]));
        assert_eq!(shared(&claims, 10, Hamilton), single(&[5, 2, 1, 1, 1, 0]));
        assert_eq!(shared(&rs(&[6, 6, 2]), 10, Hamilton), single(&[4, 4, 2]));
        assert_eq!(shared(&rs(&[6, 6, 2]), 11, Hamilton), single(&[5, 5, 1]));
    }

    #[test]
    fn the_methods_give_the_tables_of_the_records_read() {
        let claims = rs(&[46000, 25100, 12210, 8350, 8340]);
        let want = [
            (Method::Jefferson, [11, 6, 2, 1, 1]),
            (Method::Webster, [9, 5, 3, 2, 2]),
            (Method::Hamilton, [10, 5, 2, 2, 2]),
        ];
        for (m, seats) in want {
            assert_eq!(shared(&claims, 21, m), single(&seats), "{m:?}");
        }
        assert_eq!(
            apportion(&claims, 21, Method::Webster).unwrap().digest(),
            "6b539a08a8c2a3a3918f12db7c970360c7a6b028ea4fd4a7215c021e1f340d91"
        );
        // Huntington's tables (1928, pp. 92 to 103), each method he prints, in his order of the
        // five: smallest divisors, harmonic mean, equal proportions, major fractions, greatest
        // divisors.
        use Method::{Adams, Dean, Huntington, Jefferson, Webster};
        // The claims, the seats, the methods printed and the seats of each.
        type Table<'a> = (&'a [i128], u64, &'a [Method], &'a [&'a [u64]]);
        let five = [Adams, Dean, Huntington, Webster, Jefferson];
        let tables: [Table; 12] = [
            (
                &[729, 534, 337],
                16,
                &[Dean, Huntington, Webster],
                &[&[7, 5, 4], &[7, 6, 3], &[8, 5, 3]],
            ),
            (
                &[726, 539, 335],
                16,
                &five,
                &[&[7, 5, 4], &[7, 6, 3], &[7, 6, 3], &[7, 6, 3], &[8, 5, 3]],
            ),
            (
                &[729, 726, 539, 534, 337, 335],
                32,
                &five,
                &[
                    &[7, 7, 5, 5, 4, 4],
                    &[7, 7, 6, 5, 4, 3],
                    &[7, 7, 6, 6, 3, 3],
                    &[8, 7, 6, 5, 3, 3],
                    &[8, 8, 5, 5, 3, 3],
                ],
            ),
            (
                &[762, 758, 555, 351, 174],
                26,
                &five,
                &[
                    &[7, 7, 6, 4, 2],
                    &[8, 7, 5, 4, 2],
                    &[8, 7, 6, 3, 2],
                    &[8, 8, 5, 3, 2],
                    &[8, 8, 6, 3, 1],
                ],
            ),
            (
                &[9061, 7179, 5259, 3319, 1182],
                26,
                &five,
                &[
                    &[9, 7, 5, 3, 2],
                    &[9, 7, 5, 4, 1],
                    &[9, 7, 6, 3, 1],
                    &[9, 8, 5, 3, 1],
                    &[10, 7, 5, 3, 1],
                ],
            ),
            (
                &[987, 157, 156],
                13,
                &[Huntington, Webster],
                &[&[9, 2, 2], &[9, 2, 2]],
            ),
            (
                &[731, 535, 334],
                16,
                &[Huntington, Webster],
                &[&[8, 5, 3], &[8, 5, 3]],
            ),
            (
                &[729, 535, 336],
                16,
                &[Huntington, Webster],
                &[&[7, 6, 3], &[7, 6, 3]],
            ),
            (
                &[5117, 4400, 162, 161, 160],
                100,
                &[Huntington, Webster],
                &[&[51, 43, 2, 2, 2], &[51, 43, 2, 2, 2]],
            ),
            (
                &[5189, 4400, 138, 137, 136],
                100,
                &[Huntington, Webster],
                &[&[52, 45, 1, 1, 1], &[52, 45, 1, 1, 1]],
            ),
            (
                &[9215, 159, 158, 157, 156, 155],
                100,
                &[Huntington, Webster],
                &[&[90, 2, 2, 2, 2, 2], &[90, 2, 2, 2, 2, 2]],
            ),
            (
                &[8785, 126, 125, 124, 123, 122, 121, 120, 119, 118, 117],
                100,
                &[Huntington, Webster],
                &[
                    &[90, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1],
                    &[90, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1],
                ],
            ),
        ];
        for (claims, seats, methods, want) in tables {
            for (m, want) in methods.iter().zip(want) {
                assert_eq!(
                    shared(&rs(claims), seats, *m),
                    single(want),
                    "{claims:?} {m:?}"
                );
            }
        }
        // One value of each new method, by its text and its digest.
        let ex9 = rs(&[726, 539, 335]);
        for (m, sure, digest) in [
            (
                Adams,
                "7 5 4",
                "5db51e7af196edcdfcbfaacd6cc6fb8b766809bdd09d488a8961a4e99b2deef4",
            ),
            (
                Dean,
                "7 6 3",
                "b0ccd16e46ec7bc0d87a6d12379f9936693744a788add937047951a9cac56f19",
            ),
            (
                Huntington,
                "7 6 3",
                "9b739ed85e8119e3a8fe0ce34b40d79f189fc5b8df7c4b81530b7520e7465eca",
            ),
        ] {
            let s = apportion(&ex9, 16, m).unwrap();
            let text = format!(
                "pick-shares\nmethod {}\nseats 16\nsure {sure}\ntied none\nopen 0\n",
                m.as_str()
            );
            assert_eq!((s.text(), s.digest().as_str()), (text, digest));
        }
    }

    #[test]
    fn the_quotients_of_the_record_read_round_as_it_says() {
        // Quotients 3.99 and 3.01 at a ratio of 100: three seats each, rounding down.
        assert_eq!(
            shared(&rs(&[399, 301]), 6, Method::Jefferson),
            single(&[3, 3])
        );
        // Quotients 3.51 and 3.49: four and three, rounding at one half.
        assert_eq!(
            shared(&rs(&[351, 349]), 7, Method::Webster),
            single(&[4, 3])
        );
    }

    #[test]
    fn a_tie_is_given_whole() {
        for m in Method::ALL {
            assert_eq!(
                shared(&rs(&[1, 1]), 1, m),
                (vec![0, 0], vec![0, 1], 1),
                "{m:?}"
            );
            assert_eq!(
                shared(&rs(&[1, 1, 1]), MAX_SEATS, m),
                (vec![349_525; 3], vec![0, 1, 2], 1),
                "{m:?}"
            );
            assert_eq!(shared(&rs(&[0, 5]), 3, m), single(&[0, 3]), "{m:?}");
            assert_eq!(shared(&rs(&[5, 3, 2]), 0, m), single(&[0, 0, 0]), "{m:?}");
            assert_eq!(shared(&[], 0, m), single(&[]), "{m:?}");
            assert_eq!(
                shared(&[q(1, 2), q(1, 3), q(1, 6)], 6, m),
                single(&[3, 2, 1]),
                "{m:?}"
            );
        }
        use Method::{Hamilton, Jefferson, Webster};
        let tie = |sure: &[u64]| (sure.to_vec(), vec![0, 1], 1);
        assert_eq!(shared(&rs(&[2, 1]), 2, Hamilton), single(&[1, 1]));
        assert_eq!(shared(&rs(&[2, 1]), 2, Jefferson), tie(&[1, 0]));
        assert_eq!(shared(&rs(&[2, 1]), 2, Webster), single(&[1, 1]));
        assert_eq!(
            apportion(&rs(&[2, 1]), 2, Jefferson).unwrap().digest(),
            "0ed18af63c1fec8d9f775f07b5496376e237275dfa47e19ff51c28cb6822ba83"
        );
        assert_eq!(shared(&rs(&[3, 1]), 2, Hamilton), tie(&[1, 0]));
        assert_eq!(shared(&rs(&[3, 1]), 2, Jefferson), single(&[2, 0]));
        assert_eq!(shared(&rs(&[3, 1]), 2, Webster), tie(&[1, 0]));
        let sixths = [q(1, 2), q(1, 3), q(1, 6)];
        assert_eq!(shared(&sixths, 5, Hamilton), single(&[2, 2, 1]));
        assert_eq!(shared(&sixths, 5, Webster), single(&[2, 2, 1]));
        assert_eq!(
            shared(&sixths, 5, Jefferson),
            (vec![2, 1, 0], vec![0, 1, 2], 2)
        );
        // Huntington's ties of equal proportions (1928, p. 99), the only ones of serial numbers up
        // to 100, and the triple tie of major fractions (p. 100): each given whole, where he gives
        // a tie to the larger claim.
        use Method::{Adams, Dean, Huntington};
        for (claims, seats, sure) in [
            ([10, 1], 27, [24, 2]),
            ([14, 1], 52, [48, 3]),
            ([35, 6], 58, [49, 8]),
            ([18, 1], 85, [80, 4]),
        ] {
            assert_eq!(
                shared(&rs(&claims), seats, Huntington),
                tie(&sure),
                "{claims:?}"
            );
        }
        let s = apportion(&rs(&[10, 1]), 27, Huntington).unwrap();
        assert_eq!(
            s.digest(),
            "95e0911f0d6e2280ea5e766dbf0a4a8ba1cb656346703a24a19104999d709777"
        );
        assert_eq!(
            shared(&rs(&[11000, 7000, 3000]), 10, Webster),
            (vec![5, 3, 1], vec![0, 1, 2], 1)
        );
        // The divisor of no seats is 0 for the last three: a claim with no seat stands above every
        // finite bid, and of two such the larger claim first.
        for m in [Adams, Dean, Huntington] {
            let claims = rs(&[5, 3, 3, 1]);
            assert_eq!(shared(&claims, 1, m), single(&[1, 0, 0, 0]), "{m:?}");
            assert_eq!(
                shared(&claims, 2, m),
                (vec![1, 0, 0, 0], vec![1, 2], 1),
                "{m:?}"
            );
            assert_eq!(shared(&claims, 4, m), single(&[1, 1, 1, 1]), "{m:?}");
            assert_eq!(
                shared(&rs(&[1, 1, 1]), 2, m),
                (vec![0; 3], vec![0, 1, 2], 2),
                "{m:?}"
            );
            assert_eq!(shared(&rs(&[2, 1]), 2, m), single(&[1, 1]), "{m:?}");
            assert_eq!(shared(&rs(&[3, 1]), 2, m), single(&[1, 1]), "{m:?}");
        }
    }

    #[test]
    fn the_largest_sizes_are_shared_and_the_next_are_refused() {
        let top = MAX_TOTAL;
        assert_eq!(
            shared(&rs(&[top]), MAX_SEATS, Method::Hamilton),
            single(&[MAX_SEATS])
        );
        assert_eq!(
            shared(&rs(&[top - 1, 1]), MAX_SEATS, Method::Webster),
            single(&[MAX_SEATS, 0])
        );
        assert_eq!(
            shared(&rs(&[top - 1, 1]), MAX_SEATS, Method::Jefferson),
            single(&[MAX_SEATS, 0])
        );
        assert_eq!(shared(&[q(1, top)], 3, Method::Jefferson), single(&[3]));
        // Where the divisor of no seats is 0, the small claim's one seat comes before the large
        // claim's second. Equal proportions compares these by squares past 2²⁰⁰, and the
        // harmonic mean the two near claims past 2¹⁵⁰: each passed by the checker on its own limbs.
        let (near, half) = (rs(&[1 << 99, (1 << 99) - 1]), MAX_SEATS / 2);
        for m in [Method::Adams, Method::Dean, Method::Huntington] {
            let s = shared(&rs(&[top - 1, 1]), MAX_SEATS, m);
            assert_eq!(s, single(&[MAX_SEATS - 1, 1]), "{m:?}");
        }
        for m in Method::ALL.into_iter().filter(|m| *m != Method::Hamilton) {
            assert_eq!(shared(&near, MAX_SEATS, m), single(&[half, half]), "{m:?}");
        }
        for m in Method::ALL {
            let many = vec![r(1); MAX_CLAIMS + 1];
            outside_domain(apportion(&many, 1, m));
            let (sure, tied, open) = shared(&many[..MAX_CLAIMS], 1, m);
            assert_eq!((sure.len(), tied.len(), open), (MAX_CLAIMS, MAX_CLAIMS, 1));
            outside_domain(apportion(&rs(&[1]), MAX_SEATS + 1, m));
            outside_domain(apportion(&rs(&[1, -1]), 1, m));
            outside_domain(apportion(&rs(&[i128::MIN]), 0, m));
            overflow(apportion(&rs(&[i128::MAX]), 1, m));
            overflow(apportion(&rs(&[top + 1]), 0, m));
            overflow(apportion(&rs(&[top, 1]), 1, m));
            overflow(apportion(&[q(1, top + 1)], 1, m));
            overflow(apportion(&[q(1, i128::MAX), q(1, i128::MAX - 1)], 1, m));
            outside_domain(apportion(&rs(&[0, 0]), 1, m));
            outside_domain(apportion(&[], 1, m));
            // The order of the refusals: the count of claims, the seats, a negative claim, the size.
            outside_domain(apportion(&rs(&[i128::MAX, -1]), MAX_SEATS + 1, m));
            outside_domain(apportion(&rs(&[i128::MAX, -1]), 1, m));
            // The checker refuses the same claims.
            let s = Shares::new(m, 1, vec![1], vec![], 0).unwrap();
            outside_domain(verify_shares(&many, &s));
            outside_domain(verify_shares(&rs(&[-1]), &s));
            overflow(verify_shares(&rs(&[i128::MAX]), &s));
            overflow(verify_shares(&[q(1, top + 1)], &s));
            overflow(verify_shares(&rs(&[top, 1]), &s));
            outside_domain(verify_shares(&rs(&[0]), &s));
            outside_domain(verify_shares(&[], &s));
        }
    }

    #[test]
    fn shares_are_refused_where_their_parts_cannot_stand() {
        let new = |seats, sure: &[u64], tied: &[usize], open| {
            Shares::new(Method::Hamilton, seats, sure.to_vec(), tied.to_vec(), open)
        };
        outside_domain(new(1, &vec![0; MAX_CLAIMS + 1], &[], 0));
        outside_domain(new(MAX_SEATS + 1, &[1], &[], 0));
        outside_domain(new(1, &[2, 0], &[], 0));
        outside_domain(new(1, &[u64::MAX], &[], 0));
        outside_domain(new(2, &[1, 1], &[1, 0], 1));
        outside_domain(new(2, &[1, 1], &[0, 0], 1));
        outside_domain(new(2, &[1, 1], &[0, 2], 1));
        outside_domain(new(2, &[1, 1], &[0, 1], 2));
        outside_domain(new(2, &[1, 1], &[0, 1], 0));
        outside_domain(new(2, &[1, 1], &[], 1));
        outside_domain(new(2, &[1, 1], &[0], 1));
        assert!(new(MAX_SEATS, &[MAX_SEATS, 0], &[0, 1], 1).is_ok());
    }

    #[test]
    fn an_answer_takes_the_open_seats_and_no_others() {
        let s = apportion(&[q(1, 2), q(1, 3), q(1, 6)], 5, Method::Jefferson).unwrap();
        assert_eq!(s.only(), None);
        assert_eq!(s.answer(&[0, 2]).unwrap(), [3, 1, 1]);
        assert_eq!(s.answer(&[1, 2]).unwrap(), [2, 2, 1]);
        for chosen in [&[][..], &[0], &[0, 1, 2], &[1, 0], &[0, 0], &[0, 3]] {
            outside_domain(s.answer(chosen));
        }
        let fair = [[3, 2, 0], [3, 1, 1], [2, 2, 1]];
        assert!(fair.iter().all(|a| s.contains(a)));
        for not in [
            &[2, 1, 0][..],
            &[3, 2, 1],
            &[4, 1, 0],
            &[2, 1, 2],
            &[3, 2],
            &[],
        ] {
            assert!(!s.contains(not), "{not:?}");
        }
        let one = apportion(&rs(&[3, 1]), 2, Method::Jefferson).unwrap();
        assert_eq!(one.only(), Some(&[2, 0][..]));
        assert_eq!(one.answer(&[]).unwrap(), [2, 0]);
        outside_domain(one.answer(&[0]));
        assert!(one.contains(&[2, 0]) && !one.contains(&[1, 1]));
        // The largest count the constructor lets through takes its seat without overflow.
        let top = Shares::new(
            Method::Hamilton,
            MAX_SEATS,
            vec![MAX_SEATS, 0],
            vec![0, 1],
            1,
        );
        assert_eq!(top.unwrap().answer(&[0]).unwrap(), [MAX_SEATS + 1, 0]);
    }

    #[test]
    fn forged_shares_are_found_in_each_of_their_parts() {
        let claims = rs(&[2, 1]);
        let new = |m, seats, sure: &[u64], tied: &[usize], open| {
            Shares::new(m, seats, sure.to_vec(), tied.to_vec(), open).unwrap()
        };
        for m in Method::ALL {
            let true_one = apportion(&claims, 2, m).unwrap();
            let forgeries = [
                new(m, 2, &[1, 1], &[], 0),
                new(m, 2, &[2, 0], &[], 0),
                new(m, 2, &[0, 2], &[], 0),
                new(m, 2, &[1, 0], &[0, 1], 1),
                new(m, 2, &[0, 1], &[0, 1], 1),
                new(m, 2, &[1, 0], &[], 0),
                new(m, 2, &[1, 1, 0], &[], 0),
                new(m, 2, &[2], &[], 0),
                new(m, 2, &[0, 0], &[0, 1], 1),
            ];
            for f in forgeries.iter().filter(|f| **f != true_one) {
                assert!(
                    !verify_shares(&claims, f).unwrap().is_empty(),
                    "{m:?} {f:?}"
                );
            }
            assert_eq!(forgeries.iter().filter(|f| **f == true_one).count(), 1);
            // Another method's answer, and another number of seats.
            let other = new(m, 3, true_one.sure(), true_one.tied(), true_one.open());
            assert!(!verify_shares(&claims, &other).unwrap().is_empty());
            // A claim of 0 never holds a seat.
            let zero = new(m, 3, &[1, 2], &[], 0);
            assert!(!verify_shares(&rs(&[0, 5]), &zero).unwrap().is_empty());
            // With no seats the one answer is all zeros, and no claim is divided.
            assert!(verify_shares(&rs(&[0, 0]), &new(m, 0, &[0, 0], &[], 0))
                .unwrap()
                .is_empty());
            assert!(!verify_shares(&rs(&[0, 0]), &new(m, 0, &[0], &[], 0))
                .unwrap()
                .is_empty());
        }
        // Where the divisor of no seats is 0: a tie given as one answer, a small claim seated
        // before a larger, a claim left without a seat, a claim of 0 seated, and the extremes'
        // answers of the released methods, which only the checker's own limbs can tell apart.
        let claims = rs(&[5, 3, 3, 1]);
        let top = rs(&[MAX_TOTAL - 1, 1]);
        let near = rs(&[1 << 99, (1 << 99) - 1]);
        let (most, half) = (MAX_SEATS, MAX_SEATS / 2);
        for m in [Method::Adams, Method::Dean, Method::Huntington] {
            for f in [
                new(m, 2, &[1, 1, 0, 0], &[], 0),
                new(m, 2, &[1, 0, 0, 1], &[], 0),
                new(m, 2, &[2, 0, 0, 0], &[], 0),
                new(m, 2, &[1, 0, 0, 0], &[1, 2, 3], 1),
                new(m, 2, &[0, 0, 0, 0], &[0, 1, 2], 2),
                new(m, 5, &[2, 2, 1, 0], &[], 0),
            ] {
                assert!(
                    !verify_shares(&claims, &f).unwrap().is_empty(),
                    "{m:?} {f:?}"
                );
            }
            let zero = new(m, 2, &[1, 1], &[], 0);
            assert!(!verify_shares(&rs(&[0, 5]), &zero).unwrap().is_empty());
            let released = new(m, most, &[most, 0], &[], 0);
            assert!(!verify_shares(&top, &released).unwrap().is_empty(), "{m:?}");
            for off in [
                new(m, most, &[half + 1, half - 1], &[], 0),
                new(m, most, &[half, half - 1], &[0, 1], 1),
            ] {
                assert!(!verify_shares(&near, &off).unwrap().is_empty(), "{m:?}");
            }
        }
        // The checker's own text names nothing of the method: not its value, its comparison or
        // the crate's wide numbers, in the file as checked out and with carriage returns.
        let source = include_str!("pick.rs");
        for text in [source.to_string(), source.replace('\n', "\r\n")] {
            let at = text.find("pub fn verify_shares").expect("the checker");
            let body = &text[at..at + text[at..].find("\n}").expect("its end")];
            for name in [
                "apportion(",
                "compare_bids",
                "products(",
                "signpost",
                "WideInteger",
                "Bid",
            ] {
                assert!(!body.contains(name), "{name}");
            }
        }
    }

    /// Whether `a` is a fair answer, straight from the definition, in small whole numbers.
    fn fair(claims: &[i128], seats: i128, a: &[i128], method: Method) -> bool {
        let total: i128 = claims.iter().sum();
        if a.iter().sum::<i128>() != seats {
            return false;
        }
        if seats == 0 {
            return true;
        }
        if method == Method::Hamilton {
            let floor = |c: &i128| c * seats / total;
            let rem = |c: &i128| c * seats % total;
            let near = claims
                .iter()
                .zip(a)
                .all(|(c, a)| *a == floor(c) || *a == floor(c) + 1);
            let side = |up: bool| {
                let pairs = claims.iter().zip(a);
                pairs
                    .filter(move |(c, a)| (**a > floor(c)) == up)
                    .map(|(c, _)| rem(c))
            };
            return near
                && side(false)
                    .max()
                    .zip(side(true).min())
                    .is_none_or(|(d, u)| d <= u);
        }
        if matches!(method, Method::Jefferson | Method::Webster) {
            let d = |k: i128| 2 * k + if method == Method::Webster { 1 } else { 2 };
            return claims.iter().zip(a).all(|(ci, ai)| {
                let held = claims.iter().zip(a).filter(|(_, aj)| **aj >= 1);
                held.into_iter()
                    .all(|(cj, aj)| ci * d(aj - 1) <= cj * d(*ai))
            });
        }
        // Balinski and Young's divisor criteria d(k) = k, 2k(k + 1)/(2k + 1) and √(k(k + 1)), the
        // last by its square, as (p/0 or not, numerator, denominator) of c/d(k), with their
        // convention that p/0 > q/0 for p > q, and a claim of 0 at 0.
        let rank = |c: i128, k: i128| {
            if c == 0 {
                return (false, 0, 1);
            }
            let (n, d) = match method {
                Method::Adams => (c, k),
                Method::Dean => (c * (2 * k + 1), 2 * k * (k + 1)),
                _ => (c * c, k * (k + 1)),
            };
            (d == 0, n, d)
        };
        let at_most =
            |(x0, xn, xd): (bool, i128, i128), (y0, yn, yd): (bool, i128, i128)| match (x0, y0) {
                (true, true) => xn <= yn,
                (true, false) => false,
                (false, true) => true,
                (false, false) => xn * yd <= yn * xd,
            };
        claims.iter().zip(a).all(|(ci, ai)| {
            let held = claims.iter().zip(a).filter(|(_, aj)| **aj >= 1);
            held.into_iter()
                .all(|(cj, aj)| at_most(rank(*ci, *ai), rank(*cj, aj - 1)))
        })
    }

    /// Every vector of `n` counts with this sum.
    fn vectors(n: usize, sum: i128) -> Vec<Vec<i128>> {
        if n == 0 {
            return if sum == 0 { vec![vec![]] } else { vec![] };
        }
        let mut all = Vec::new();
        for first in 0..=sum {
            for mut rest in vectors(n - 1, sum - first) {
                rest.insert(0, first);
                all.push(rest);
            }
        }
        all
    }

    #[test]
    fn the_value_is_exactly_the_set_of_fair_answers_on_every_small_case() {
        let (mut cases, mut whole) = (0, 0);
        for n in 1..=3usize {
            for code in 0..5usize.pow(n as u32) {
                let claims: Vec<i128> = (0..n)
                    .map(|i| (code / 5usize.pow(i as u32) % 5) as i128)
                    .collect();
                if claims.iter().all(|c| *c == 0) {
                    continue;
                }
                let exact = rs(&claims);
                let scaled: Vec<Rational> = claims.iter().map(|c| q(c * 7, 3)).collect();
                for seats in 0..=6u64 {
                    for m in Method::ALL {
                        let s = apportion(&exact, seats, m).unwrap();
                        assert!(
                            verify_shares(&exact, &s).unwrap().is_empty(),
                            "{claims:?} {seats} {m:?}"
                        );
                        for a in vectors(n, seats as i128) {
                            let counts: Vec<u64> = a.iter().map(|x| *x as u64).collect();
                            assert_eq!(
                                s.contains(&counts),
                                fair(&claims, seats as i128, &a, m),
                                "{claims:?} {seats} {m:?} {a:?}"
                            );
                        }
                        // Scaling every claim by one positive fraction changes nothing.
                        assert_eq!(apportion(&scaled, seats, m).unwrap(), s);
                        // A claim of 0 gets no seat, and the counts and the open seats make the seats.
                        assert!(claims.iter().zip(s.sure()).all(|(c, a)| *c > 0 || *a == 0));
                        assert_eq!(s.sure().iter().sum::<u64>() + s.open(), seats);
                        // Where every quota is whole, the quotas are the one answer.
                        let total: i128 = claims.iter().sum();
                        if claims.iter().all(|c| c * seats as i128 % total == 0) {
                            let quotas: Vec<u64> = claims
                                .iter()
                                .map(|c| (c * seats as i128 / total) as u64)
                                .collect();
                            assert_eq!(s.only(), Some(&quotas[..]), "{claims:?} {seats} {m:?}");
                            whole += 1;
                        }
                        // A divisor method takes no seat away when one is added.
                        let next = apportion(&exact, seats + 1, m).unwrap();
                        if let (Some(a), Some(b), true) =
                            (s.only(), next.only(), m != Method::Hamilton)
                        {
                            assert!(
                                a.iter().zip(b).all(|(a, b)| a <= b),
                                "{claims:?} {seats} {m:?}"
                            );
                        }
                        cases += 1;
                    }
                }
            }
        }
        assert_eq!(cases, (4 + 24 + 124) * 7 * 6);
        assert!(whole > 1000, "{whole}");
    }

    #[test]
    fn shares_follow_their_claims_when_the_claims_are_moved() {
        let (claims, moved) = (rs(&[5, 1, 5, 2]), rs(&[2, 5, 5, 1]));
        for m in Method::ALL {
            for seats in 0..=9 {
                let (a, b) = (shared(&claims, seats, m), shared(&moved, seats, m));
                // Claim i of the first list is claim at[i] of the second.
                let at = [1usize, 3, 2, 0];
                let sure: Vec<u64> = (0..4).map(|i| b.0[at[i]]).collect();
                let mut tied: Vec<usize> = a.1.iter().map(|i| at[*i]).collect();
                tied.sort_unstable();
                // Two equal claims may change places, which changes neither list.
                assert_eq!((a.2, tied.len()), (b.2, b.1.len()), "{m:?} {seats}");
                assert_eq!(
                    sure.iter().sum::<u64>(),
                    a.0.iter().sum::<u64>(),
                    "{m:?} {seats}"
                );
                assert_eq!((sure[1], sure[3]), (a.0[1], a.0[3]), "{m:?} {seats}");
            }
        }
    }
}
