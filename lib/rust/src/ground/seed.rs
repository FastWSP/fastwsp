//! `seed`: one seed, named substreams.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - SEED-STREAMS one seed, named substreams: [`Seed::stream`], [`Seed`], [`Stream`], implemented
//! - SEED-ROUND a fraction rounded onto a grid, up with the chance of its remainder: [`round_onto`], [`verify_rounded`], [`Rounded`], implemented
//! - SEED-CHOICE one option drawn in proportion to its weight, or to exp of it, with no float: [`choose`], [`verify_choice`], [`Choice`], [`Scale`], [`MAX_CHOICES`], implemented
//!
//! One seed fixes every random choice (L4, NB §15.2). Each kind of draw takes its own stream,
//! keyed by the seed together with the stream's name, so adding a consumer never moves another's
//! draws.
//!
//! The generator is counter-based: draw `k` of a stream with key `K` is
//!
//! $$x_k = \operatorname{mix}(K + (k+1)\,\gamma \bmod 2^{64}), \qquad \gamma = \texttt{0x9e3779b97f4a7c15}$$
//!
//! so the k-th draw needs none of the k−1 before it. This is the SplitMix generator of Steele, Lea
//! and Flood (2014), with its golden gamma, read at a counter; `mix` is Stafford's Mix13 (2011).
//! A stream's key is
//!
//! $$K = \operatorname{mix}(\text{seed} \oplus \operatorname{fnv1a}(\text{name}))$$
//!
//! where `fnv1a` is the 64-bit FNV-1a hash of the name's UTF-8 bytes (Fowler, Noll and Vo,
//! 1991). Everything is integer arithmetic, so every platform draws the same bits.

use crate::error::amount;
use crate::ground::num::Rational;
use crate::ground::text::{hex, sha256};
use crate::Error;

/// SplitMix's golden gamma, `2^64 / φ` rounded to odd.
pub(crate) const GAMMA: u64 = 0x9e37_79b9_7f4a_7c15;

/// Stafford's Mix13 finalizer.
const fn mix(z: u64) -> u64 {
    let z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// The 64-bit FNV-1a hash: XOR each byte in, then multiply by the FNV prime. `lex::fnv1a64`
/// is this function.
pub(crate) const fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        h = (h ^ bytes[i] as u64).wrapping_mul(0x0000_0100_0000_01b3);
        i += 1;
    }
    h
}

/// The one seed of a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Seed(pub u64);

impl Seed {
    /// The stream with this name, from its first draw. The same seed and name always give the
    /// same stream; names are part of the API and are written into the ledger.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::seed::Seed;
    ///
    /// let mut a = Seed(7).stream("data.split");
    /// let mut b = Seed(7).stream("data.split");
    /// let draws = (0..5).map(|_| a.below(10)).collect::<Result<Vec<u64>, _>>()?;
    /// assert_eq!(draws, (0..5).map(|_| b.below(10)).collect::<Result<Vec<u64>, _>>()?);
    /// assert!(draws.iter().all(|&d| d < 10));
    /// // Another name is another stream.
    /// assert_ne!(Seed(7).stream("data.split").next_u64(), Seed(7).stream("oracle.batch").next_u64());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn stream(&self, name: &str) -> Stream {
        Stream {
            key: mix(self.0 ^ fnv1a(name.as_bytes())),
            next: 0,
        }
    }
}

impl Seed {
    /// Draw `k` of the stream `name`: `self.stream(name).at(k)`.
    pub fn draw(&self, name: &str, k: u64) -> u64 {
        self.stream(name).at(k)
    }
}

/// A named stream of 64-bit draws.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Stream {
    key: u64,
    next: u64,
}

impl Stream {
    /// Draw `k`, counted from 0, without moving the stream.
    pub const fn at(&self, k: u64) -> u64 {
        mix(self.key.wrapping_add(GAMMA.wrapping_mul(k.wrapping_add(1))))
    }

    /// The number of draws taken so far.
    pub const fn position(&self) -> u64 {
        self.next
    }

    /// The next draw.
    pub fn next_u64(&mut self) -> u64 {
        let v = self.at(self.next);
        self.next = self.next.wrapping_add(1);
        v
    }

    /// Fisher–Yates from the top: for `top = n − 1` down to `1`, exchange place `top` with place
    /// `below(top + 1)`.
    pub(crate) fn shuffle<T>(&mut self, g: &mut [T]) -> Result<(), Error> {
        for top in (1..g.len()).rev() {
            let k = self.below(top as u64 + 1)? as usize;
            g.swap(top, k);
        }
        Ok(())
    }

    /// A uniform draw from `0..n`, without bias: a draw `x ≥ ⌊2^64/n⌋·n` is rejected and the
    /// stream moves on to its next counter; otherwise the result is `x mod n`. `n` must be at
    /// least 1.
    pub fn below(&mut self, n: u64) -> Result<u64, Error> {
        if n == 0 {
            return Err(Error::OutsideDomain {
                operation: "a uniform draw",
                reason: "there is nothing to draw from".into(),
            });
        }
        let n128 = u128::from(n);
        let limit = (1u128 << 64) / n128 * n128;
        loop {
            let x = self.next_u64();
            if u128::from(x) < limit {
                return Ok(x % n);
            }
        }
    }

    /// A uniform draw from `[0, 1)`: the top 53 bits of the next draw, times `2^-53`.
    pub fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
    }
}

/// The most options one weighted draw takes: 2^20.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::seed::{choose, Scale, Seed, MAX_CHOICES};
///
/// let stream = Seed(7).stream("choice");
/// let too_many = vec![Rational::ONE; MAX_CHOICES + 1];
/// assert_eq!(choose(&too_many, Scale::Plain, &stream, 0, 64).unwrap_err().name(), "OutsideDomain");
/// ```
pub const MAX_CHOICES: usize = 1 << 20;

const OP_ROUND: &str = "a rounding onto a grid";
const OP_CHOICE: &str = "a weighted draw";

fn outside(operation: &'static str, reason: String) -> Error {
    Error::OutsideDomain { operation, reason }
}

/// A fraction rounded onto a grid by chance: the fraction `x` and the grid's step, the grid
/// points `low` at or below `x` and `high` the next one up, the chance `(x − low)/grid` of going
/// up, and the words of the stream it read, from position `at`, `used` of them. On the grid
/// `low` and `high` are `x`, the chance is 0 and no word is read. Built from its parts and
/// refused only where they cannot stand; whether it is the true outcome is
/// [`verify_rounded`]'s to say.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::seed::{round_onto, Rounded, Seed};
///
/// let stream = Seed(7).stream("round");
/// let r = round_onto(&Rational::new(7, 3)?, &Rational::new(1, 2)?, &stream, 0)?;
/// assert_eq!((r.low(), r.high(), r.chance()), (&Rational::integer(2), &Rational::new(5, 2)?, &Rational::new(2, 3)?));
/// assert_eq!((r.at(), r.used(), r.up(), r.result()), (0, 1, true, &Rational::new(5, 2)?));
/// let again = Rounded::new(*r.x(), *r.grid(), *r.low(), *r.high(), *r.chance(), r.at(), r.used(), r.up())?;
/// assert_eq!(again, r);
/// assert_eq!(r.digest(), "4e7d34456166371adc1d6d55e16ec4f5c173f58a9109b8ebcc62a8d35326b6e1");
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Rounded {
    x: Rational,
    grid: Rational,
    low: Rational,
    high: Rational,
    chance: Rational,
    at: u64,
    used: u64,
    up: bool,
}

impl Rounded {
    /// A rounding from its parts.
    ///
    /// # Errors
    ///
    /// [`Error::OutsideDomain`] when the grid is not above 0, the chance lies outside `[0, 1)`,
    /// a chance of 0 has a word read or goes up, or a chance above 0 has no word read.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        x: Rational,
        grid: Rational,
        low: Rational,
        high: Rational,
        chance: Rational,
        at: u64,
        used: u64,
        up: bool,
    ) -> Result<Self, Error> {
        if grid <= Rational::ZERO {
            return Err(outside(
                OP_ROUND,
                format!("the grid is {grid}; it is above 0"),
            ));
        }
        if chance < Rational::ZERO || chance >= Rational::ONE {
            return Err(outside(
                OP_ROUND,
                format!("the chance of going up is {chance}; it lies from 0 up to but not 1"),
            ));
        }
        if chance == Rational::ZERO && (used != 0 || up) {
            return Err(outside(
                OP_ROUND,
                "a value on the grid reads no word and does not go up".into(),
            ));
        }
        if chance != Rational::ZERO && used == 0 {
            return Err(outside(
                OP_ROUND,
                "a value off the grid reads one word at least".into(),
            ));
        }
        Ok(Self {
            x,
            grid,
            low,
            high,
            chance,
            at,
            used,
            up,
        })
    }

    /// The fraction rounded.
    pub fn x(&self) -> &Rational {
        &self.x
    }

    /// The grid's step.
    pub fn grid(&self) -> &Rational {
        &self.grid
    }

    /// The grid point at or below `x`.
    pub fn low(&self) -> &Rational {
        &self.low
    }

    /// The next grid point up; `x` itself when `x` is on the grid.
    pub fn high(&self) -> &Rational {
        &self.high
    }

    /// The chance of going up, `(x − low)/grid`, from 0 up to but not 1.
    pub fn chance(&self) -> &Rational {
        &self.chance
    }

    /// The position of the first word read.
    pub fn at(&self) -> u64 {
        self.at
    }

    /// The number of words read.
    pub fn used(&self) -> u64 {
        self.used
    }

    /// Whether it went up.
    pub fn up(&self) -> bool {
        self.up
    }

    /// `high` when it went up, otherwise `low`.
    pub fn result(&self) -> &Rational {
        if self.up {
            &self.high
        } else {
            &self.low
        }
    }

    /// Its canonical text: the lines `seed-rounded`, `x`, `grid`, `low`, `high`, `chance`, `at`,
    /// `used` and `up` (`yes` or `no`), each value after one space and each line ended by a
    /// line feed.
    pub fn text(&self) -> String {
        format!(
            "seed-rounded\nx {}\ngrid {}\nlow {}\nhigh {}\nchance {}\nat {}\nused {}\nup {}\n",
            self.x,
            self.grid,
            self.low,
            self.high,
            self.chance,
            self.at,
            self.used,
            if self.up { "yes" } else { "no" }
        )
    }

    /// [`text`](Self::text) as UTF-8.
    pub fn bytes(&self) -> Vec<u8> {
        self.text().into_bytes()
    }

    /// The SHA-256 of [`bytes`](Self::bytes), in lower-case hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }
}

/// `x` rounded onto the grid of the whole multiples of `grid`, down or up, going up with the
/// chance `(x − low)/grid`: the grid points either side are `low = ⌊x/grid⌋ · grid` and
/// `high = low + grid`, and one uniform draw below the denominator `b` of `x/grid`, by
/// [`Stream::below`]'s rule on the words from position `at`, goes up exactly when it is below
/// the numerator of that chance. On the grid nothing is read. The stream is not moved: a caller
/// who goes on reads from `at + used`. The mean of the result over the draw is `x`.
///
/// # Errors
///
/// [`Error::OutsideDomain`] when `grid` is not above 0; then [`Error::Overflow`] when `x/grid`
/// does not fit, and off the grid when a grid point does not fit or `b` is above `u64::MAX`.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::seed::{round_onto, Seed};
///
/// let stream = Seed(7).stream("round");
/// let (x, grid) = (Rational::new(7, 3)?, Rational::new(1, 2)?);
/// assert!(round_onto(&x, &grid, &stream, 0)?.up());
/// assert!(!round_onto(&x, &grid, &stream, 1)?.up());
/// // On the grid, the value itself, and no word read.
/// let five = round_onto(&Rational::integer(5), &Rational::ONE, &stream, 0)?;
/// assert_eq!((five.result(), five.used()), (&Rational::integer(5), 0));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn round_onto(
    x: &Rational,
    grid: &Rational,
    stream: &Stream,
    at: u64,
) -> Result<Rounded, Error> {
    if *grid <= Rational::ZERO {
        return Err(outside(
            OP_ROUND,
            format!("the grid is {grid}; it is above 0"),
        ));
    }
    let t = x.checked_div(grid)?;
    let (n, b) = (t.numerator(), t.denominator());
    let (q, a) = (n.div_euclid(b), n.rem_euclid(b));
    if a == 0 {
        return Ok(Rounded {
            x: *x,
            grid: *grid,
            low: *x,
            high: *x,
            chance: Rational::ZERO,
            at,
            used: 0,
            up: false,
        });
    }
    // Off the grid the denominator of t is 2 at least, so |q| <= 2^126 and q + 1 fits.
    let low = Rational::integer(q).checked_mul(grid)?;
    let high = Rational::integer(q + 1).checked_mul(grid)?;
    let below = u64::try_from(b).map_err(|_| Error::Overflow {
        operation: OP_ROUND,
    })?;
    let mut words = Stream {
        key: stream.key,
        next: at,
    };
    let u = words.below(below)?;
    Ok(Rounded {
        x: *x,
        grid: *grid,
        low,
        high,
        chance: Rational::new(a, b)?,
        at,
        used: words.next.wrapping_sub(at),
        up: u128::from(u) < a.unsigned_abs(),
    })
}

/// The reasons `rounded` is not the true rounding of its own `x` onto its own grid from its own
/// position on `stream`, empty when it is. Written apart from [`round_onto`]: it forms the chance
/// and the grid points again, and replays the draw from the words, reading `stream.at` and
/// testing each word against the last whole multiple itself; it reads exactly the words the
/// true draw reads, whatever `used` claims.
///
/// # Errors
///
/// What [`round_onto`] refuses on the record's `x` and grid.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::seed::{round_onto, verify_rounded, Rounded, Seed};
///
/// let stream = Seed(7).stream("round");
/// let r = round_onto(&Rational::new(7, 3)?, &Rational::new(1, 2)?, &stream, 0)?;
/// assert!(verify_rounded(&stream, &r)?.is_empty());
/// let down = Rounded::new(*r.x(), *r.grid(), *r.low(), *r.high(), *r.chance(), 0, 1, false)?;
/// assert!(!verify_rounded(&stream, &down)?.is_empty());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn verify_rounded(stream: &Stream, rounded: &Rounded) -> Result<Vec<String>, Error> {
    let (x, grid, operation) = (&rounded.x, &rounded.grid, "a rounding onto a grid");
    if *grid <= Rational::ZERO {
        let reason = format!("the grid is {grid}; it is above 0");
        return Err(Error::OutsideDomain { operation, reason });
    }
    let t = x.checked_div(grid)?;
    let (n, b) = (t.numerator(), t.denominator());
    let (q, a) = (n.div_euclid(b), n.rem_euclid(b));
    let mut reasons = Vec::new();
    let chance = &rounded.chance;
    if chance.numerator() != a || chance.denominator() != b {
        reasons.push(format!("the chance is {chance}, and x/grid leaves {a}/{b}"));
    }
    if a == 0 {
        for (name, end) in [("low", &rounded.low), ("high", &rounded.high)] {
            if end != x {
                reasons.push(format!("{x} is on the grid, and {name} is {end}"));
            }
        }
        if rounded.used != 0 || rounded.up {
            reasons.push(format!(
                "{x} is on the grid, and a word was read or it went up"
            ));
        }
        return Ok(reasons);
    }
    let low = Rational::integer(q).checked_mul(grid)?;
    let high = Rational::integer(q + 1).checked_mul(grid)?;
    let m = u64::try_from(b).map_err(|_| Error::Overflow { operation })?;
    for (name, given, want) in [("low", &rounded.low, &low), ("high", &rounded.high, &high)] {
        if *given != *want {
            reasons.push(format!("{name} is {given}, and the grid point is {want}"));
        }
    }
    // The replay: the words from `at`, up to the first below the last whole multiple of m.
    let limit = (1u128 << 64) / u128::from(m) * u128::from(m);
    let mut read: u64 = 0;
    let word = loop {
        let w = stream.at(rounded.at.wrapping_add(read));
        read = read.wrapping_add(1);
        if u128::from(w) < limit {
            break w;
        }
    };
    if read != rounded.used {
        let (record, draw) = (amount(rounded.used, "word"), amount(read, "word"));
        reasons.push(format!("the record reads {record}, and the draw {draw}"));
    }
    let up = u128::from(word % m) < a.unsigned_abs();
    if rounded.up != up {
        reasons.push(format!("up is {}, and the draw gives {up}", rounded.up));
    }
    Ok(reasons)
}

/// How a weight is read: as it is, or as the exponent of `exp`, so that an option is drawn in
/// proportion to `exp` of its number.
///
/// # Example
///
/// ```
/// use fastwsp::ground::seed::Scale;
///
/// assert_eq!(Scale::read("exp")?, Scale::Exp);
/// assert_eq!(Scale::ALL.map(Scale::as_str), ["plain", "exp"]);
/// assert!(Scale::read("softmax").is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Scale {
    /// The weight as it is.
    Plain,
    /// `exp` of the number given.
    Exp,
}

impl crate::Choice for Scale {
    const OPERATION: &'static str = OP_CHOICE;
    const ALL: &'static [Self] = &Self::ALL;
    const WORDS: &'static [&'static str] = &["plain", "exp"];

    fn read(word: &str) -> Result<Self, crate::Error> {
        Scale::read(word)
    }
}

impl Scale {
    /// The two scales, in this order.
    pub const ALL: [Scale; 2] = [Scale::Plain, Scale::Exp];

    /// The scale's word: `plain` or `exp`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Scale::Plain => "plain",
            Scale::Exp => "exp",
        }
    }

    /// The scale a word names.
    ///
    /// # Errors
    ///
    /// [`Error::OutsideDomain`] for any other word.
    pub fn read(word: &str) -> Result<Self, Error> {
        Scale::ALL
            .into_iter()
            .find(|s| s.as_str() == word)
            .ok_or_else(|| outside(OP_CHOICE, format!("{word:?} is not plain or exp")))
    }
}

/// One weighted draw: the scale, the number of options, the option drawn, and what it read, from
/// position `at`: `used` words in `draws` uniform draws, `refused` of its rounds picking an
/// option and not accepting it. Built from its parts and refused only where they cannot stand;
/// whether it is the true draw is [`verify_choice`]'s to say.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::seed::{choose, Choice, Scale, Seed};
///
/// let weights = [1, 2, 3].map(Rational::integer);
/// let c = choose(&weights, Scale::Plain, &Seed(7).stream("choice"), 0, 64)?;
/// assert_eq!((c.index(), c.used(), c.draws(), c.refused()), (0, 2, 2, 0));
/// assert_eq!(c, Choice::new(Scale::Plain, 3, 0, 0, 2, 2, 0)?);
/// assert_eq!(c.text(), "seed-choice\nscale plain\noptions 3\nat 0\nused 2\ndraws 2\nrefused 0\nindex 0\n");
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Choice {
    scale: Scale,
    options: usize,
    index: usize,
    at: u64,
    used: u64,
    draws: u32,
    refused: u32,
}

impl Choice {
    /// A draw from its parts.
    ///
    /// # Errors
    ///
    /// [`Error::OutsideDomain`] when `options` is 0 or above [`MAX_CHOICES`], `index` is not
    /// below `options`, `draws` is 0, `used` is below `draws`, or `refused` is not below `draws`.
    pub fn new(
        scale: Scale,
        options: usize,
        index: usize,
        at: u64,
        used: u64,
        draws: u32,
        refused: u32,
    ) -> Result<Self, Error> {
        let fault = if options == 0 || options > MAX_CHOICES {
            Some(format!("{options} options; from 1 to {MAX_CHOICES}"))
        } else if index >= options {
            Some(format!("the option {index} is not below {options}"))
        } else if draws == 0 {
            Some("a draw makes one uniform draw at least".into())
        } else if used < u64::from(draws) {
            Some(format!(
                "{} cannot hold {}",
                amount(used, "word"),
                amount(draws, "uniform draw")
            ))
        } else if refused >= draws {
            Some(format!(
                "{} refused in {}",
                amount(refused, "round"),
                amount(draws, "uniform draw")
            ))
        } else {
            None
        };
        match fault {
            Some(reason) => Err(outside(OP_CHOICE, reason)),
            None => Ok(Self {
                scale,
                options,
                index,
                at,
                used,
                draws,
                refused,
            }),
        }
    }

    /// The scale the weights were read on.
    pub fn scale(&self) -> Scale {
        self.scale
    }

    /// The number of options.
    pub fn options(&self) -> usize {
        self.options
    }

    /// The option drawn, counted from 0.
    pub fn index(&self) -> usize {
        self.index
    }

    /// The position of the first word read.
    pub fn at(&self) -> u64 {
        self.at
    }

    /// The number of words read.
    pub fn used(&self) -> u64 {
        self.used
    }

    /// The number of uniform draws made.
    pub fn draws(&self) -> u32 {
        self.draws
    }

    /// The number of rounds that picked an option and did not accept it.
    pub fn refused(&self) -> u32 {
        self.refused
    }

    /// Its canonical text: the lines `seed-choice`, `scale`, `options`, `at`, `used`, `draws`,
    /// `refused` and `index`, each value after one space and each line ended by a line feed.
    pub fn text(&self) -> String {
        format!(
            "seed-choice\nscale {}\noptions {}\nat {}\nused {}\ndraws {}\nrefused {}\nindex {}\n",
            self.scale.as_str(),
            self.options,
            self.at,
            self.used,
            self.draws,
            self.refused,
            self.index
        )
    }

    /// [`text`](Self::text) as UTF-8.
    pub fn bytes(&self) -> Vec<u8> {
        self.text().into_bytes()
    }

    /// The SHA-256 of [`bytes`](Self::bytes), in lower-case hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }
}

/// An option's share as the draw reads it: for a plain weight its ratio to the largest, `a/b`
/// with `whole` 0; for a weight on the exp scale its gap below the largest, `whole + a/b` with
/// `a < b`.
struct Share {
    whole: u128,
    a: u64,
    b: u64,
}

fn share(w: &Rational, top: &Rational, scale: Scale) -> Result<Share, Error> {
    let part = match scale {
        Scale::Plain => w.checked_div(top)?,
        Scale::Exp if w == top => Rational::ZERO,
        Scale::Exp => top.checked_sub(w)?,
    };
    let b = u64::try_from(part.denominator()).map_err(|_| Error::Overflow {
        operation: OP_CHOICE,
    })?;
    // The part is at least 0, and a plain ratio at most 1.
    let p = part.numerator().unsigned_abs();
    Ok(match scale {
        Scale::Plain => Share {
            whole: 0,
            a: p as u64,
            b,
        },
        Scale::Exp => Share {
            whole: p / u128::from(b),
            a: (p % u128::from(b)) as u64,
            b,
        },
    })
}

/// The uniform draws of one weighted draw, counted against its budget.
struct Draws {
    words: Stream,
    made: u32,
    budget: u32,
}

impl Draws {
    /// One uniform draw below `m`, or the budget spent.
    fn below(&mut self, m: u64) -> Result<u64, Error> {
        if self.made == self.budget {
            return Err(Error::BudgetSpent {
                budget: self.budget,
            });
        }
        self.made += 1;
        self.words.below(m)
    }

    /// A coin of bias `(a/b)/k`, for `a <= b`: a draw below `b` under `a`, then a draw below
    /// `k` that is 0; `k = 1` makes no second draw, and `a = b` no first.
    fn flip(&mut self, a: u64, b: u64, k: u64) -> Result<bool, Error> {
        if a < b && self.below(b)? >= a {
            return Ok(false);
        }
        Ok(k == 1 || self.below(k)? == 0)
    }

    /// A coin of bias `exp(−a/b)`, for `0 < a/b <= 1`: flips of bias `(a/b)/k` for `k = 1, 2,
    /// ...` up to the first that fails, and 1 exactly when that `k` is odd.
    fn trial(&mut self, a: u64, b: u64) -> Result<bool, Error> {
        let mut k: u64 = 1;
        while self.flip(a, b, k)? {
            k += 1;
        }
        Ok(k % 2 == 1)
    }

    /// A coin of bias `exp(−g)` for the gap `g = whole + a/b`: `whole` coins of bias `exp(−1)`,
    /// 0 at the first that is 0, then one of bias `exp(−a/b)`.
    fn coin(&mut self, g: &Share) -> Result<bool, Error> {
        let mut left = g.whole;
        while left > 0 {
            if !self.trial(1, 1)? {
                return Ok(false);
            }
            left -= 1;
        }
        Ok(g.a == 0 || self.trial(g.a, g.b)?)
    }
}

/// One option drawn from `weights`, each in proportion to its weight ([`Scale::Plain`]) or to
/// `exp` of it ([`Scale::Exp`]), by rejection with no float and no exponential computed: a round
/// picks an option by a uniform draw and accepts it with its weight's share of the largest, by
/// one draw below that share's denominator, or on the exp scale with the chance `exp(−g)` of
/// its gap `g` below the largest, by the coin of Canonne, Kamath and Steinke (2020, their
/// Algorithm 1), each of its coins of bias `γ/K` two uniform draws; a refused round draws
/// again. Every draw is [`Stream::below`]'s, on the words from position `at`, and the stream is
/// not moved. At most `budget` uniform draws are made.
///
/// # Errors
///
/// [`Error::OutsideDomain`] for no weight or more than [`MAX_CHOICES`]; then, plain, for a
/// negative weight, then for every weight zero; then [`Error::Overflow`], option by option,
/// where a share or a gap does not fit or its denominator is above `u64::MAX`; then
/// [`Error::BudgetSpent`] where one draw more than `budget` is needed.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::seed::{choose, Scale, Seed};
///
/// let stream = Seed(7).stream("choice");
/// let gaps = [Rational::ZERO, Rational::integer(-1), Rational::new(-1, 2)?];
/// let c = choose(&gaps, Scale::Exp, &stream, 0, 64)?;
/// assert_eq!((c.index(), c.draws(), c.refused()), (0, 1, 0));
/// let weights = [1, 2, 3].map(Rational::integer);
/// assert_eq!(choose(&weights, Scale::Plain, &stream, 0, 0).unwrap_err().name(), "BudgetSpent");
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn choose(
    weights: &[Rational],
    scale: Scale,
    stream: &Stream,
    at: u64,
    budget: u32,
) -> Result<Choice, Error> {
    let n = weights.len();
    if n == 0 {
        return Err(outside(OP_CHOICE, "there is no weight to draw from".into()));
    }
    if n > MAX_CHOICES {
        return Err(outside(
            OP_CHOICE,
            format!("{n} weights; a draw takes at most {MAX_CHOICES}"),
        ));
    }
    let mut top = weights[0];
    let mut negative = false;
    for w in weights {
        top = top.max(*w);
        negative |= *w < Rational::ZERO;
    }
    if scale == Scale::Plain && negative {
        return Err(outside(OP_CHOICE, "a plain weight is negative".into()));
    }
    if scale == Scale::Plain && top == Rational::ZERO {
        return Err(outside(OP_CHOICE, "every weight is zero".into()));
    }
    for w in weights {
        share(w, &top, scale)?;
    }
    let mut d = Draws {
        words: Stream {
            key: stream.key,
            next: at,
        },
        made: 0,
        budget,
    };
    let mut refused = 0;
    loop {
        let i = d.below(n as u64)? as usize;
        let s = share(&weights[i], &top, scale)?;
        let accepted = match scale {
            Scale::Plain => s.a == s.b || (s.a > 0 && d.below(s.b)? < s.a),
            Scale::Exp => d.coin(&s)?,
        };
        if accepted {
            return Ok(Choice {
                scale,
                options: n,
                index: i,
                at,
                used: d.words.next.wrapping_sub(at),
                draws: d.made,
                refused,
            });
        }
        refused += 1;
    }
}

/// The reasons `choice` is not the true draw from `weights` on its own scale from its own
/// position on `stream`, empty when it is. Written apart from [`choose`]: it forms each share
/// again and replays the rounds from the words, reading `stream.at` and testing each word
/// against the last whole multiple itself, and stops as soon as it would pass the record's
/// draws or words.
///
/// # Errors
///
/// What [`choose`] refuses on `weights` under the record's scale, but the budget.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::seed::{choose, verify_choice, Choice, Scale, Seed};
///
/// let stream = Seed(7).stream("choice");
/// let weights = [1, 2, 3].map(Rational::integer);
/// let c = choose(&weights, Scale::Plain, &stream, 0, 64)?;
/// assert!(verify_choice(&weights, &stream, &c)?.is_empty());
/// let forged = Choice::new(Scale::Plain, 3, 2, 0, 2, 2, 0)?;
/// assert!(!verify_choice(&weights, &stream, &forged)?.is_empty());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn verify_choice(
    weights: &[Rational],
    stream: &Stream,
    choice: &Choice,
) -> Result<Vec<String>, Error> {
    let (n, plain) = (weights.len(), choice.scale == Scale::Plain);
    let operation = "a weighted draw";
    let fault = |reason: &str| Error::OutsideDomain {
        operation,
        reason: reason.into(),
    };
    if n == 0 || n > MAX_CHOICES {
        return Err(fault("the number of weights is not from 1 to 2^20"));
    }
    if plain && weights.iter().any(|w| w.numerator() < 0) {
        return Err(fault("a plain weight is negative"));
    }
    if plain && weights.iter().all(|w| w.numerator() == 0) {
        return Err(fault("every weight is zero"));
    }
    let top = *weights.iter().max().unwrap_or(&Rational::ZERO);
    // Each option's part (whole, a, b): its ratio a/b to the largest, or its gap whole + a/b.
    let part = |w: &Rational| -> Result<(u128, u64, u64), Error> {
        let g = match (plain, *w == top) {
            (true, _) => w.checked_div(&top)?,
            (false, true) => Rational::ZERO,
            (false, false) => top.checked_sub(w)?,
        };
        let b = u64::try_from(g.denominator()).map_err(|_| Error::Overflow { operation })?;
        let (p, d) = (g.numerator().unsigned_abs(), u128::from(b));
        let (whole, a) = if plain { (0, p) } else { (p / d, p % d) };
        Ok((whole, a as u64, b))
    };
    for w in weights {
        part(w)?;
    }
    let mut reasons = Vec::new();
    if choice.options != n {
        let (options, weights) = (amount(choice.options, "option"), amount(n, "weight"));
        reasons.push(format!("{options}, and {weights}"));
    }
    if choice.index >= n {
        reasons.push(format!("the option {} is not one of {n}", choice.index));
    }
    // The replay's words and draws, never past the record's.
    struct Replay<'a> {
        stream: &'a Stream,
        at: u64,
        words: u64,
        draws: u32,
        most: (u64, u32),
    }
    impl Replay<'_> {
        fn draw(&mut self, m: u64) -> Option<u64> {
            if self.draws >= self.most.1 {
                return None;
            }
            self.draws += 1;
            let limit = (1u128 << 64) / u128::from(m) * u128::from(m);
            while self.words < self.most.0 {
                let w = self.stream.at(self.at.wrapping_add(self.words));
                self.words += 1;
                if u128::from(w) < limit {
                    return Some(w % m);
                }
            }
            None
        }
        // exp(-a/b), 0 < a/b <= 1: K grows while u < a (u below b) and v = 0 (v below K, K > 1).
        fn bernoulli(&mut self, a: u64, b: u64) -> Option<bool> {
            let mut k: u64 = 1;
            while !(a < b && self.draw(b)? >= a) && (k == 1 || self.draw(k)? == 0) {
                k += 1;
            }
            Some(k % 2 == 1)
        }
        // exp(-g) for the gap g = whole + a/b.
        fn gap(&mut self, mut left: u128, a: u64, b: u64) -> Option<bool> {
            while left > 0 && self.bernoulli(1, 1)? {
                left -= 1;
            }
            Some(left == 0 && (a == 0 || self.bernoulli(a, b)?))
        }
    }
    let (at, most) = (choice.at, (choice.used, choice.draws));
    let (mut r, mut refused) = (
        Replay {
            stream,
            at,
            words: 0,
            draws: 0,
            most,
        },
        0u32,
    );
    let accepted = loop {
        let Some(i) = r.draw(n as u64) else {
            break None;
        };
        let (whole, a, b) = part(&weights[i as usize])?;
        let held = match (plain, a) {
            (true, 0) => Some(false),
            (true, _) if a == b => Some(true),
            (true, _) => r.draw(b).map(|u| u < a),
            (false, _) => r.gap(whole, a, b),
        };
        match held {
            None => break None,
            Some(true) => break Some(i),
            Some(false) => refused += 1,
        }
    };
    let Some(index) = accepted else {
        let (w, d) = (amount(choice.used, "word"), amount(choice.draws, "draw"));
        reasons.push(format!("from {at} no option is accepted in {w} and {d}"));
        return Ok(reasons);
    };
    for (name, record, replay) in [
        ("index", choice.index as u64, index),
        ("used", choice.used, r.words),
        ("draws", u64::from(choice.draws), u64::from(r.draws)),
        ("refused", u64::from(choice.refused), u64::from(refused)),
    ] {
        if record != replay {
            reasons.push(format!("{name} is {record}, and the replay gives {replay}"));
        }
    }
    Ok(reasons)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zero_key_gives_splitmix64_from_state_zero() {
        // SplitMix64 started at state 0, as an independent reference computes it.
        let s = Stream { key: 0, next: 0 };
        assert_eq!(s.at(0), 0xe220_a839_7b1d_cdaf);
        assert_eq!(s.at(1), 0x6e78_9e6a_a1b9_65f4);
        assert_eq!(s.at(2), 0x06c4_5d18_8009_454f);
    }

    #[test]
    fn the_vectors_of_a_second_implementation() {
        assert_eq!(fnv1a(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(mix(0), 0);
        assert_eq!(fnv1a(b"data.D1.threshold"), 0x1a46_6559_bc5b_491f);
        let mut s = Seed(20261204).stream("data.D1.threshold");
        assert_eq!(s.key, 0x5297_749b_ed14_b61d);
        assert_eq!(
            [s.at(0), s.at(1), s.at(2)],
            [
                0xefce_3f2e_ccc6_cf7a,
                0xd13e_509e_f760_8a7c,
                0x54dd_1a30_41cc_b839
            ]
        );
        assert_eq!(s.at(1_000_000), 0xfbde_1668_a15a_d69f);
        assert_eq!(s.unit(), 0.936_740_826_535_948_6);
        let mut split = Seed(20261204).stream("data.split");
        assert_eq!(split.key, 0x61ab_32df_e7f4_d875);
        assert_eq!(
            [split.at(0), split.at(1), split.at(2)],
            [
                0x90b2_5367_6b87_7a55,
                0x24c2_d5e4_8064_b516,
                0xde28_3abf_f86f_5967
            ]
        );
        assert_eq!((split.below(10).unwrap(), split.position()), (7, 1));
        let batch = Seed(0).stream("oracle.batch");
        assert_eq!(batch.key, 0xa588_e1b1_f683_2ac4);
        assert_eq!(
            [batch.at(0), batch.at(1), batch.at(2)],
            [
                0xa33b_bc71_47e8_da1a,
                0x291c_d240_9b91_1cec,
                0x5855_7d97_a7a2_2e25
            ]
        );
        // Read at its counter, a draw equals the stepping generator's.
        let mut step = Seed(20261204).stream("data.D1.threshold");
        let mut last = 0;
        for _ in 0..=1000 {
            last = step.next_u64();
        }
        assert_eq!(last, step.at(1000));
    }

    #[test]
    fn a_draw_is_fixed_by_seed_name_and_position_only() {
        let mut a = Seed(20261204).stream("net.random");
        let b = Seed(20261204).stream("net.random");
        let firsts: Vec<u64> = (0..5).map(|_| a.next_u64()).collect();
        assert_eq!(firsts, (0..5).map(|k| b.at(k)).collect::<Vec<_>>());
        assert_eq!(a.position(), 5);
        assert_ne!(Seed(20261204).stream("data.split").at(0), b.at(0));
        assert_ne!(Seed(20261205).stream("net.random").at(0), b.at(0));
        // Names that share their first eight bytes, or differ only by trailing zero bytes.
        assert_ne!(
            Seed(1).stream("abcdefgh1").at(0),
            Seed(1).stream("abcdefgh2").at(0)
        );
        assert_ne!(Seed(1).stream("a").at(0), Seed(1).stream("a\0").at(0));
    }

    #[test]
    fn below_is_in_range_and_refuses_zero() {
        let mut s = Seed(7).stream("t");
        let mut seen = [0u32; 6];
        for _ in 0..6000 {
            seen[s.below(6).unwrap() as usize] += 1;
        }
        assert!(seen.iter().all(|&c| (900..1100).contains(&c)), "{seen:?}");
        assert_eq!(s.below(1).unwrap(), 0);
        assert_eq!(s.below(0).unwrap_err().name(), "OutsideDomain");
    }

    #[test]
    fn a_draw_past_the_last_whole_multiple_is_rejected_and_the_stream_moves_on() {
        let seed = Seed(20_261_204);
        assert_eq!(seed.draw("half", 5), seed.stream("half").at(5));
        // From 0..2^63 + 1, one whole multiple fits in 2^64: about half the draws are rejected.
        let n = (1u64 << 63) + 1;
        let raw: Vec<u64> = (0..64).map(|k| seed.draw("half", k)).collect();
        let kept: Vec<u64> = raw.iter().copied().filter(|x| *x < n).take(8).collect();
        let mut stream = seed.stream("half");
        let drawn: Vec<u64> = (0..8).map(|_| stream.below(n).unwrap()).collect();
        assert_eq!(drawn, kept);
        let used = raw.iter().position(|x| *x == kept[7]).unwrap() + 1;
        assert!(raw[..used].iter().any(|x| *x >= n), "no draw was rejected");
        assert_eq!(stream.next_u64(), raw[used]);
    }
}

#[cfg(test)]
mod draw_tests {
    use super::*;

    fn r(n: i128, d: i128) -> Rational {
        Rational::new(n, d).unwrap()
    }

    fn int(n: i128) -> Rational {
        Rational::integer(n)
    }

    fn round(x: Rational, grid: Rational, s: &Stream, at: u64) -> Rounded {
        let out = round_onto(&x, &grid, s, at).unwrap();
        assert_eq!(verify_rounded(s, &out).unwrap(), Vec::<String>::new());
        out
    }

    fn pick(w: &[Rational], scale: Scale, s: &Stream, at: u64, budget: u32) -> Choice {
        let out = choose(w, scale, s, at, budget).unwrap();
        assert_eq!(verify_choice(w, s, &out).unwrap(), Vec::<String>::new());
        out
    }

    fn summary(c: &Choice) -> (usize, u64, u32, u32) {
        (c.index(), c.used(), c.draws(), c.refused())
    }

    #[test]
    fn the_worked_roundings_hold_to_the_byte() {
        let s = Seed(7).stream("round");
        assert_eq!(s.key, 0xad41_875a_0a2b_d0aa);
        assert_eq!(
            [s.at(0), s.at(1), s.at(2)],
            [
                0x586d_d735_ed0c_ede4,
                0x3fdc_2ad9_2df7_f6b0,
                0xf3d7_4353_2e6a_3c99
            ]
        );
        // R-1.
        let a = round(r(7, 3), r(1, 2), &s, 0);
        assert_eq!(
            (a.low(), a.high(), a.chance()),
            (&int(2), &r(5, 2), &r(2, 3))
        );
        assert_eq!((a.used(), a.up(), a.result()), (1, true, &r(5, 2)));
        assert_eq!(
            a.text(),
            "seed-rounded\nx 7/3\ngrid 1/2\nlow 2\nhigh 5/2\nchance 2/3\nat 0\nused 1\nup yes\n"
        );
        assert_eq!(a.bytes().len(), 73);
        assert_eq!(
            a.digest(),
            "4e7d34456166371adc1d6d55e16ec4f5c173f58a9109b8ebcc62a8d35326b6e1"
        );
        assert_eq!(s.position(), 0);
        // R-2.
        let up = |s: &Stream, at| round(r(7, 3), r(1, 2), s, at).up();
        assert_eq!(
            [
                up(&s, 1),
                up(&s, 2),
                up(&s, u64::MAX),
                up(&Seed(8).stream("round"), 0)
            ],
            [false, true, false, false]
        );
        assert_eq!(round(r(7, 3), r(1, 2), &s, 1).result(), &int(2));
        assert_eq!(round(r(7, 3), r(1, 2), &s, u64::MAX).used(), 1);
        // R-3 to R-6.
        let b = round(r(-1, 4), int(1), &s, 0);
        assert_eq!(
            (b.low(), b.high(), b.chance(), b.up(), b.result()),
            (&int(-1), &int(0), &r(3, 4), true, &int(0))
        );
        for (x, g) in [(int(5), int(1)), (int(0), r(1, 3))] {
            let c = round(x, g, &s, 0);
            assert_eq!(
                (c.low(), c.high(), c.chance(), c.used(), c.up()),
                (&x, &x, &Rational::ZERO, 0, false)
            );
        }
        let c = round(r(1, 3), r(1, 1000), &s, 0);
        assert_eq!(
            (c.low(), c.high(), c.chance(), c.up()),
            (&r(333, 1000), &r(167, 500), &r(1, 3), true)
        );
        let c = round(r(15432, 125), r(1, 100), &s, 0);
        assert_eq!(
            (c.low(), c.high(), c.chance(), c.up()),
            (&r(2469, 20), &r(6173, 50), &r(3, 5), false)
        );
        // R-7, on a stream whose first word the stream's own tests hold.
        let split = Seed(20_261_204).stream("data.split");
        let c = round(r(19, 8), r(1, 4), &split, 0);
        assert_eq!(
            (c.low(), c.high(), c.chance(), c.up()),
            (&r(9, 4), &r(5, 2), &r(1, 2), false)
        );
        // R-8.
        let c = round(r(23, 6), r(1, 2), &s, 0);
        assert_eq!(
            (c.low(), c.high(), c.chance(), c.up()),
            (&r(7, 2), &int(4), &r(2, 3), true)
        );
        let c = round(r(5, 3), r(5, 14), &s, 0);
        assert_eq!(
            (c.low(), c.high(), c.chance(), c.up()),
            (&r(10, 7), &r(25, 14), &r(2, 3), true)
        );
        // R-15 and R-16: 1 + 1/10, and a quarter of the way.
        let c = round(r(11, 10), int(1), &s, 0);
        assert_eq!(
            (c.low(), c.high(), c.chance(), c.used(), c.up(), c.result()),
            (&int(1), &int(2), &r(1, 10), 1, false, &int(1))
        );
        let c = round(r(1, 4), int(1), &s, 0);
        assert_eq!(
            (c.low(), c.high(), c.chance(), c.used(), c.up(), c.result()),
            (&int(0), &int(1), &r(1, 4), 1, true, &int(1))
        );
    }

    #[test]
    fn the_roundings_at_the_ends_of_the_integers() {
        let s = Seed(7).stream("round");
        // R-9: on the grid at the ends of i128.
        for (x, g) in [
            (int(i128::MAX), int(1)),
            (int(i128::MIN), int(1)),
            (int(i128::MIN), int(2)),
            (int(i128::MAX - 1), int(2)),
            (int(1), r(1, i128::MAX)),
        ] {
            let c = round(x, g, &s, 0);
            assert_eq!((c.result(), c.used()), (&x, 0));
        }
        // R-10.
        assert_eq!(
            round_onto(&int(i128::MAX), &int(2), &s, 0)
                .unwrap_err()
                .name(),
            "Overflow"
        );
        let c = round(int(i128::MIN + 1), int(2), &s, 0);
        assert_eq!(
            (c.low(), c.high(), c.chance(), c.up()),
            (&int(i128::MIN), &int(i128::MIN + 2), &r(1, 2), true)
        );
        // R-11.
        let c = round(r(1, u64::MAX.into()), int(1), &s, 0);
        assert_eq!(
            (c.chance(), c.used(), c.up()),
            (&r(1, u64::MAX.into()), 1, false)
        );
        assert_eq!(
            round_onto(&r(1, 1 << 64), &int(1), &s, 0)
                .unwrap_err()
                .name(),
            "Overflow"
        );
        // R-12: three words past the last whole multiple of 2^63 + 1, then one below it.
        let c = round(r(1, (1 << 63) + 1), int(1), &s, 2);
        assert_eq!((c.used(), c.up()), (4, false));
        assert!(c.text().ends_with("at 2\nused 4\nup no\n"));
        assert_eq!(c.bytes().len(), 104);
        assert_eq!(
            c.digest(),
            "1a26719be9b433017d207c3b8add96afbdf01059c4c6c9abcaf098a54b4ce37f"
        );
        assert_eq!(
            [s.at(3), s.at(4), s.at(5)],
            [
                0xf557_4b8a_597b_b7c9,
                0xbc2d_947e_1b74_fe4c,
                0x0dd6_c2a9_3b3e_7783
            ]
        );
        // R-13: twelve roundings, each where the last ended.
        let mut at = 0;
        let mut ups = Vec::new();
        for _ in 0..12 {
            let c = round(r(1, 3), int(1), &s, at);
            ups.push(u8::from(c.up()));
            at += c.used();
        }
        assert_eq!((ups, at), (vec![1, 0, 0, 0, 0, 0, 1, 0, 1, 0, 0, 0], 12));
        // R-14: over seeds, and over positions.
        let ups = (0..3000)
            .filter(|&k| round(r(7, 3), r(1, 2), &Seed(k).stream("round"), 0).up())
            .count();
        assert_eq!(ups, 1997);
        assert_eq!(
            (0..3000)
                .filter(|&at| round(r(7, 3), r(1, 2), &s, at).up())
                .count(),
            2018
        );
    }

    #[test]
    fn every_rounding_refusal_by_its_name_in_order() {
        let s = Seed(7).stream("round");
        let name = |x: Rational, g: Rational| round_onto(&x, &g, &s, 0).unwrap_err().name();
        for (x, g, want) in [
            (r(1, 2), int(0), "OutsideDomain"),
            (r(1, 2), int(-1), "OutsideDomain"),
            (r(1, 2 * (1 << 64)), int(0), "OutsideDomain"),
            (r(1, 2), int(i128::MAX), "Overflow"),
            (int(2), r(1, i128::MAX), "Overflow"),
            (int(i128::MAX), int(2), "Overflow"),
            (r(1, 1 << 64), int(1), "Overflow"),
        ] {
            assert_eq!(name(x, g), want, "{x} {g}");
        }
        for (x, g) in [
            (r(1, 2), int(0)),
            (r(1, 2), int(i128::MAX)),
            (r(1, 1 << 64), int(1)),
            (int(i128::MAX), int(2)),
        ] {
            let forged = Rounded {
                x,
                grid: g,
                low: x,
                high: x,
                chance: Rational::ZERO,
                at: 0,
                used: 0,
                up: false,
            };
            assert_eq!(verify_rounded(&s, &forged).unwrap_err().name(), name(x, g));
        }
        let new = |chance: Rational, used: u64, up: bool| {
            Rounded::new(int(1), int(1), int(1), int(1), chance, 0, used, up)
        };
        for (chance, used, up) in [
            (int(1), 1, false),
            (Rational::ZERO, 1, false),
            (Rational::ZERO, 0, true),
            (r(-1, 2), 1, false),
            (r(1, 2), 0, false),
        ] {
            assert_eq!(new(chance, used, up).unwrap_err().name(), "OutsideDomain");
        }
        assert_eq!(
            Rounded::new(int(1), int(0), int(1), int(1), Rational::ZERO, 0, 0, false)
                .unwrap_err()
                .name(),
            "OutsideDomain"
        );
        assert!(new(Rational::ZERO, 0, false).is_ok());
    }

    #[test]
    fn a_rounding_keeps_its_mean_and_reads_by_the_rule_of_below() {
        // R1 to R3 and R5, on every p/d with p from -24 to 24 and d to 8, on six grids, at eight
        // positions of two streams.
        let grids = [int(1), r(1, 2), r(1, 3), r(2, 3), int(3), r(1, 10)];
        for s in [Seed(0).stream("round"), Seed(u64::MAX).stream("x")] {
            for d in 1..=8 {
                for p in -24..=24 {
                    let x = r(p, d);
                    for g in &grids {
                        for at in [0, 1, 2, 3, 4, 5, 6, u64::MAX] {
                            let c = round(x, *g, &s, at);
                            assert_eq!(
                                c.low()
                                    .checked_add(&c.chance().checked_mul(g).unwrap())
                                    .unwrap(),
                                x
                            );
                            if c.chance() == &Rational::ZERO {
                                assert_eq!((c.low(), c.high(), c.used()), (&x, &x, 0));
                                continue;
                            }
                            assert!(c.low() < &x && &x < c.high());
                            assert_eq!(c.high().checked_sub(c.low()).unwrap(), *g);
                            let b = c.chance().denominator() as u64;
                            let limit = (1u128 << 64) / u128::from(b) * u128::from(b);
                            let words: Vec<u64> =
                                (0..c.used()).map(|j| s.at(at.wrapping_add(j))).collect();
                            let (last, before) = words.split_last().unwrap();
                            assert!(
                                before.iter().all(|w| u128::from(*w) >= limit)
                                    && u128::from(*last) < limit
                            );
                            assert_eq!(c.up(), (*last % b) < c.chance().numerator() as u64);
                            // R5: moved by a whole number of steps, and scaled.
                            let k = int(3);
                            let moved = round(
                                x.checked_add(&k.checked_mul(g).unwrap()).unwrap(),
                                *g,
                                &s,
                                at,
                            );
                            assert_eq!(
                                (moved.chance(), moved.used(), moved.up()),
                                (c.chance(), c.used(), c.up())
                            );
                            assert_eq!(
                                moved.low(),
                                &c.low().checked_add(&k.checked_mul(g).unwrap()).unwrap()
                            );
                            let f = r(7, 5);
                            let scaled = round(
                                x.checked_mul(&f).unwrap(),
                                g.checked_mul(&f).unwrap(),
                                &s,
                                at,
                            );
                            assert_eq!(
                                (scaled.chance(), scaled.used(), scaled.up()),
                                (c.chance(), c.used(), c.up())
                            );
                            assert_eq!(scaled.high(), &c.high().checked_mul(&f).unwrap());
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_forged_rounding_gives_a_reason() {
        let s = Seed(7).stream("round");
        let one = |c: &Rounded, f: &dyn Fn(&mut Rounded)| {
            let mut forged = c.clone();
            f(&mut forged);
            forged
        };
        let mut cases = vec![
            (round(r(7, 3), r(1, 2), &s, 0), s.clone()),
            (round(r(1, (1 << 63) + 1), int(1), &s, 2), s.clone()),
            (round(int(5), int(1), &s, 0), s.clone()),
        ];
        for k in 0..200u64 {
            let x = r(
                i128::from(s.at(k) % 2001) - 1000,
                i128::from(s.at(k) % 97) + 1,
            );
            let grid = r(1, i128::from(s.at(k + 1) % 50) + 1);
            let stream = Seed(k).stream("round");
            cases.push((round(x, grid, &stream, k), stream));
        }
        let tiny = r(1, 1 << 40);
        for (c, stream) in &cases {
            let (c, stream) = (c, stream.clone());
            assert!(verify_rounded(&stream, c).unwrap().is_empty());
            let rebuilt =
                Rounded::new(c.x, c.grid, c.low, c.high, c.chance, c.at, c.used, c.up).unwrap();
            assert!(verify_rounded(&stream, &rebuilt).unwrap().is_empty());
            let forgeries: Vec<Rounded> = vec![
                one(c, &|f| f.low = f.low.checked_add(&tiny).unwrap()),
                one(c, &|f| f.low = int(i128::MIN)),
                one(c, &|f| f.high = f.high.checked_sub(&tiny).unwrap()),
                one(c, &|f| f.high = int(i128::MAX)),
                one(c, &|f| {
                    f.chance = if f.chance == Rational::ZERO {
                        r(1, 2)
                    } else {
                        Rational::ZERO
                    }
                }),
                one(c, &|f| f.used = f.used.wrapping_add(1)),
                one(c, &|f| f.used = u64::MAX),
                one(c, &|f| f.up = !f.up),
            ];
            for f in forgeries {
                assert!(!verify_rounded(&stream, &f).unwrap().is_empty(), "{f:?}");
            }
        }
        // A forged record off the grid with no word read reaches the replay and gives a reason.
        let forged = Rounded::new(
            r(7, 3),
            r(1, 2),
            int(2),
            r(5, 2),
            Rational::ZERO,
            0,
            0,
            false,
        )
        .unwrap();
        assert!(!verify_rounded(&s, &forged).unwrap().is_empty());
    }

    #[test]
    fn the_worked_draws_hold_to_the_byte() {
        let s = Seed(7).stream("choice");
        assert_eq!(s.key, 0xe476_a187_23f4_99f7);
        assert_eq!(
            [s.at(0), s.at(1), s.at(2)],
            [
                0x204c_21ff_c93d_39b3,
                0xa53d_f184_9fbb_70ef,
                0xd83f_bf31_45a3_7091
            ]
        );
        let w123 = [int(1), int(2), int(3)];
        // C-1.
        let c = pick(&w123, Scale::Plain, &s, 0, 64);
        assert_eq!(summary(&c), (0, 2, 2, 0));
        assert_eq!(
            c.text(),
            "seed-choice\nscale plain\noptions 3\nat 0\nused 2\ndraws 2\nrefused 0\nindex 0\n"
        );
        assert_eq!(c.bytes().len(), 72);
        assert_eq!(
            c.digest(),
            "998e4eca15fd6271b4dd9ce7e076390fcb101cfc82bfe46e1fa80b1d5df5f717"
        );
        // C-2.
        let at = |k: u64| pick(&w123, Scale::Plain, &Seed(k).stream("choice"), 0, 64);
        assert_eq!(
            [0, 1, 2, 3].map(|k| (at(k).index(), at(k).draws())),
            [(1, 2), (2, 1), (0, 2), (1, 2)]
        );
        let c = pick(&w123, Scale::Plain, &s, 2, 64);
        assert_eq!((c.index(), c.used()), (0, 2));
        // C-3.
        assert_eq!(
            pick(&[r(1, 2), r(1, 3), r(1, 6)], Scale::Plain, &s, 0, 64).draws(),
            1
        );
        assert_eq!(
            summary(&pick(&[int(5)], Scale::Plain, &s, 0, 64)),
            (0, 1, 1, 0)
        );
        let c = pick(&[int(0), int(0), int(4)], Scale::Plain, &s, 0, 64);
        assert_eq!((c.index(), c.draws(), c.refused()), (2, 6, 5));
        assert_eq!(
            pick(&[r(7, 3), r(14, 3), int(7)], Scale::Plain, &s, 0, 64),
            pick(&w123, Scale::Plain, &s, 0, 64)
        );
        // C-4.
        let gaps = [int(0), int(-1), r(-1, 2)];
        let c = pick(&gaps, Scale::Exp, &s, 0, 64);
        assert_eq!(summary(&c), (0, 1, 1, 0));
        assert_eq!(
            c.text(),
            "seed-choice\nscale exp\noptions 3\nat 0\nused 1\ndraws 1\nrefused 0\nindex 0\n"
        );
        assert_eq!(c.bytes().len(), 70);
        assert_eq!(
            c.digest(),
            "bfcc84d7b99c88b690260a90c4fdcb2ced23472e6f70f7b0cf7a0ecec2772d25"
        );
        // C-5 and C-6.
        let e = |k: u64| pick(&gaps, Scale::Exp, &Seed(k).stream("choice"), 0, 64);
        assert_eq!((e(3).index(), e(3).draws(), e(3).refused()), (1, 3, 0));
        assert_eq!((e(0).index(), e(0).draws(), e(0).refused()), (0, 3, 1));
        assert_eq!((e(1).index(), e(1).draws()), (2, 2));
        assert_eq!((e(2).index(), e(2).draws()), (0, 1));
        // C-7.
        assert_eq!(
            pick(&[int(100), int(99), r(199, 2)], Scale::Exp, &s, 0, 64),
            c
        );
        let far = pick(&[int(0), r(-5, 2)], Scale::Exp, &s, 0, 64);
        assert_eq!((far.index(), far.draws(), far.refused()), (0, 25, 7));
        assert_eq!(
            pick(
                &[int(0), r(-5, 2)],
                Scale::Exp,
                &Seed(3).stream("choice"),
                0,
                64
            )
            .draws(),
            1
        );
        assert_eq!(
            summary(&pick(&[int(3)], Scale::Exp, &s, 0, 64)),
            (0, 1, 1, 0)
        );
        let vast = pick(&[int(0), int(-(10i128.pow(30)))], Scale::Exp, &s, 0, 64);
        assert_eq!((vast.index(), vast.draws(), vast.refused()), (0, 25, 7));
        // C-14: a gap whose whole part passes 64 bits.
        let wide = pick(&[int(0), r(-(2 * (1 << 64) + 1), 2)], Scale::Exp, &s, 0, 64);
        assert_eq!(summary(&wide), (0, 25, 25, 7));
    }

    #[test]
    fn the_draws_at_the_ends_of_the_integers() {
        let s = Seed(7).stream("choice");
        let w123 = [int(1), int(2), int(3)];
        // C-8.
        for w in [
            [int(i128::MAX), int(i128::MAX)],
            [int(i128::MIN), int(i128::MIN)],
        ] {
            assert_eq!(
                (
                    pick(&w, Scale::Exp, &s, 0, 64).index(),
                    pick(&w, Scale::Exp, &s, 0, 64).draws()
                ),
                (1, 1)
            );
        }
        for w in [[int(i128::MAX), int(i128::MIN)], [int(-1), int(i128::MIN)]] {
            assert_eq!(
                choose(&w, Scale::Exp, &s, 0, 64).unwrap_err().name(),
                "Overflow"
            );
            assert_eq!(
                verify_choice(&w, &s, &Choice::new(Scale::Exp, 2, 0, 0, 1, 1, 0).unwrap())
                    .unwrap_err()
                    .name(),
                "Overflow"
            );
        }
        // C-9.
        let s3 = Seed(3).stream("choice");
        assert_eq!(
            choose(&w123, Scale::Plain, &s3, 0, 0).unwrap_err(),
            Error::BudgetSpent { budget: 0 }
        );
        assert_eq!(
            choose(&w123, Scale::Plain, &s3, 0, 1).unwrap_err(),
            Error::BudgetSpent { budget: 1 }
        );
        assert_eq!(pick(&w123, Scale::Plain, &s3, 0, 2).index(), 1);
        let s2 = Seed(2).stream("choice");
        let gaps = [int(0), int(-1), r(-1, 2)];
        assert_eq!(
            choose(&gaps, Scale::Exp, &s2, 0, 0).unwrap_err(),
            Error::BudgetSpent { budget: 0 }
        );
        assert_eq!(pick(&gaps, Scale::Exp, &s2, 0, 1).index(), 0);
        // C-10.
        let m = i128::from(u64::MAX);
        let c = pick(&[int(1), r(1, m)], Scale::Plain, &s, 0, 64);
        assert_eq!((c.index(), c.draws(), c.refused()), (0, 17, 8));
        assert_eq!(
            choose(&[int(1), r(1, 1 << 64)], Scale::Plain, &s, 0, 64)
                .unwrap_err()
                .name(),
            "Overflow"
        );
        let c = pick(&[int(0), r(-1, m)], Scale::Exp, &s, 0, 64);
        assert_eq!((c.index(), c.draws()), (1, 2));
        assert_eq!(
            choose(&[int(0), r(-1, 1 << 64)], Scale::Exp, &s, 0, 64)
                .unwrap_err()
                .name(),
            "Overflow"
        );
        // C-11: from the last position the words wrap to position 0.
        let c = pick(&w123, Scale::Plain, &s, u64::MAX, 64);
        assert_eq!(s.at(u64::MAX), 0xe904_8158_6142_650e);
        assert_eq!(summary(&c), (0, 2, 2, 0));
        assert!(c.text().contains("\nat 18446744073709551615\n"));
        assert_eq!(
            c.digest(),
            "9e527447b29790b75181f3a3a18b272267abb31228ea3995900542a8ef383e6c"
        );
        // A budget of u32::MAX is no refusal.
        assert_eq!(
            pick(&w123, Scale::Plain, &s, 0, u32::MAX),
            pick(&w123, Scale::Plain, &s, 0, 64)
        );
    }

    #[test]
    fn the_widest_draw_and_one_past_it() {
        // C-12.
        let s = Seed(7).stream("choice");
        let ones = vec![Rational::ONE; MAX_CHOICES];
        let c = pick(&ones, Scale::Plain, &s, 0, 64);
        assert_eq!(
            (c.index(), c.draws(), c.options()),
            (866_739, 1, MAX_CHOICES)
        );
        assert_eq!(c.index() as u64, s.at(0) % (1 << 20));
        let more = vec![Rational::ONE; MAX_CHOICES + 1];
        assert_eq!(
            choose(&more, Scale::Plain, &s, 0, 64).unwrap_err().name(),
            "OutsideDomain"
        );
        assert_eq!(
            verify_choice(&more, &s, &c).unwrap_err().name(),
            "OutsideDomain"
        );
    }

    #[test]
    fn every_draw_refusal_by_its_name_in_order() {
        let s = Seed(7).stream("choice");
        let name =
            |w: &[Rational], scale, budget| choose(w, scale, &s, 0, budget).unwrap_err().name();
        let record = Choice::new(Scale::Plain, 2, 0, 0, 1, 1, 0).unwrap();
        for (w, scale, want) in [
            (vec![], Scale::Plain, "OutsideDomain"),
            (vec![], Scale::Exp, "OutsideDomain"),
            (vec![int(1), int(-1)], Scale::Plain, "OutsideDomain"),
            (vec![int(0), int(0)], Scale::Plain, "OutsideDomain"),
            (vec![int(i128::MIN)], Scale::Plain, "OutsideDomain"),
            // A negative weight is refused before a share that does not fit.
            (
                vec![r(1, 1 << 64), int(1), int(-1)],
                Scale::Plain,
                "OutsideDomain",
            ),
            (vec![int(1), r(1, 1 << 64)], Scale::Plain, "Overflow"),
            (vec![int(0), r(-1, 1 << 64)], Scale::Exp, "Overflow"),
        ] {
            assert_eq!(name(&w, scale, 0), want, "{w:?}");
            let record = Choice {
                scale,
                ..record.clone()
            };
            assert_eq!(verify_choice(&w, &s, &record).unwrap_err().name(), want);
        }
        assert_eq!(name(&[int(1)], Scale::Plain, 0), "BudgetSpent");
        assert_eq!(
            name(&[int(1), int(2), int(3)], Scale::Plain, 1),
            "BudgetSpent"
        );
        let new = |options, index, used, draws, refused| {
            Choice::new(Scale::Plain, options, index, 0, used, draws, refused)
        };
        for (options, index, used, draws, refused) in [
            (0, 0, 1, 1, 0),
            (MAX_CHOICES + 1, 0, 1, 1, 0),
            (3, 3, 1, 1, 0),
            (3, 0, 1, 0, 0),
            (3, 0, 1, 2, 0),
            (3, 0, 4, 2, 2),
            (3, 0, 1, 1, u32::MAX),
        ] {
            assert_eq!(
                new(options, index, used, draws, refused)
                    .unwrap_err()
                    .name(),
                "OutsideDomain"
            );
        }
        assert!(new(
            MAX_CHOICES,
            MAX_CHOICES - 1,
            u64::MAX,
            u32::MAX,
            u32::MAX - 1
        )
        .is_ok());
        assert_eq!(Scale::read("softmax").unwrap_err().name(), "OutsideDomain");
        for sc in Scale::ALL {
            assert_eq!(Scale::read(sc.as_str()).unwrap(), sc);
        }
    }

    #[test]
    fn the_counts_of_many_seeds_meet_the_vectors() {
        // C-13, for a reference written apart to meet.
        let tally = |w: &[Rational], scale| {
            let mut counts = vec![0u32; w.len()];
            let (mut draws, mut refused, mut most) = (0, 0, 0);
            for k in 0..6000 {
                let c = choose(w, scale, &Seed(k).stream("choice"), 0, 1 << 20).unwrap();
                counts[c.index()] += 1;
                (draws, refused, most) = (
                    draws + c.draws(),
                    refused + c.refused(),
                    most.max(c.draws()),
                );
            }
            (counts, draws, refused, most)
        };
        assert_eq!(
            tally(&[int(1), int(2), int(3)], Scale::Plain),
            (vec![1017, 1991, 2992], 14_798, 2895, 16)
        );
        assert_eq!(
            tally(&[int(0), int(-1), r(-1, 2)], Scale::Exp),
            (vec![2960, 1107, 1933], 20_595, 3146, 28)
        );
        assert_eq!(
            tally(&[r(1, 2), r(1, 3), r(1, 6)], Scale::Plain).0,
            vec![2978, 1995, 1027]
        );
    }

    #[test]
    fn the_shares_of_the_draw_are_the_weights() {
        // C1: on every list of 1 to 3 weights from {0, 1/2, 1, 2, 3}, not all zero, the share of
        // option i is a_i of b_i values of the draw, so its chance is w_i over their sum.
        let values = [int(0), r(1, 2), int(1), int(2), int(3)];
        let mut lists: Vec<Vec<Rational>> = Vec::new();
        for n in 1..=3u32 {
            for code in 0..5usize.pow(n) {
                let w: Vec<Rational> = (0..n).map(|i| values[code / 5usize.pow(i) % 5]).collect();
                if w.iter().any(|x| *x != Rational::ZERO) {
                    lists.push(w);
                }
            }
        }
        assert_eq!(lists.len(), 152);
        for w in &lists {
            let top = *w.iter().max().unwrap();
            let sum = w
                .iter()
                .fold(Rational::ZERO, |a, x| a.checked_add(x).unwrap());
            let shares: Vec<Rational> = w
                .iter()
                .map(|x| {
                    let s = share(x, &top, Scale::Plain).unwrap();
                    r(s.a.into(), s.b.into())
                })
                .collect();
            let total = shares
                .iter()
                .fold(Rational::ZERO, |a, x| a.checked_add(x).unwrap());
            for (x, sh) in w.iter().zip(&shares) {
                assert_eq!(
                    sh.checked_div(&total).unwrap(),
                    x.checked_div(&sum).unwrap()
                );
            }
            // C4: an option of weight zero is never drawn.
            for at in 0..64 {
                let c = pick(w, Scale::Plain, &Seed(at).stream("c1"), at, 1 << 12);
                assert_ne!(w[c.index()], Rational::ZERO);
            }
        }
        // C2: a flip of bias (a/b)/K accepts a of the b·K pairs of its two draws.
        for b in 1..=8u64 {
            for a in 0..=b {
                for k in 1..=6u64 {
                    let pairs = (0..b).flat_map(|u| (0..k).map(move |v| (u, v)));
                    let held = pairs
                        .filter(|&(u, v)| (a == b || u < a) && (k == 1 || v == 0))
                        .count() as u64;
                    assert_eq!(held, a, "{a}/{b} at {k}");
                }
            }
        }
    }

    #[test]
    fn a_draw_keeps_its_laws() {
        let w = [int(1), int(2), int(3)];
        let gaps = [int(0), int(-1), r(-1, 2)];
        for k in 0..300u64 {
            let s = Seed(k).stream("laws");
            for (list, scale) in [(&w, Scale::Plain), (&gaps, Scale::Exp)] {
                let c = pick(list, scale, &s, k, 1 << 16);
                // C3.
                assert!(c.used() >= u64::from(c.draws()) && c.draws() > c.refused());
                // C5.
                let moved: Vec<Rational> = match scale {
                    Scale::Plain => list
                        .iter()
                        .map(|x| x.checked_mul(&r(7, 3)).unwrap())
                        .collect(),
                    Scale::Exp => list
                        .iter()
                        .map(|x| x.checked_add(&int(100)).unwrap())
                        .collect(),
                };
                assert_eq!(pick(&moved, scale, &s, k, 1 << 16), c);
                assert!(verify_choice(&moved, &s, &c).unwrap().is_empty());
                // C6: any budget at least its draws gives the same value, and one less is spent.
                assert_eq!(pick(list, scale, &s, k, c.draws()), c);
                assert_eq!(
                    choose(list, scale, &s, k, c.draws() - 1).unwrap_err(),
                    Error::BudgetSpent {
                        budget: c.draws() - 1
                    }
                );
            }
            // C4: all weights equal, and one option.
            for scale in Scale::ALL {
                let c = pick(&[r(2, 3); 5], scale, &s, k, 64);
                assert_eq!(c.draws(), 1);
                assert_eq!(c.index() as u64, s.at(k) % 5);
                assert_eq!(
                    summary(&pick(&[int(-4)], Scale::Exp, &s, k, 64)),
                    (0, 1, 1, 0)
                );
            }
        }
    }

    #[test]
    fn a_forged_draw_gives_a_reason() {
        let w = [int(1), int(2), int(3)];
        let gaps = [int(0), int(-1), r(-1, 2)];
        let mut cases = Vec::new();
        for k in 0..200u64 {
            let s = Seed(k).stream("forge");
            cases.push((w.to_vec(), pick(&w, Scale::Plain, &s, k, 64), s.clone()));
            cases.push((gaps.to_vec(), pick(&gaps, Scale::Exp, &s, k, 64), s));
        }
        for (list, c, s) in &cases {
            let rebuilt = Choice::new(
                c.scale, c.options, c.index, c.at, c.used, c.draws, c.refused,
            )
            .unwrap();
            assert!(verify_choice(list, s, &rebuilt).unwrap().is_empty());
            let mut forged = vec![
                Choice {
                    index: (c.index + 1) % 3,
                    ..c.clone()
                },
                Choice {
                    used: c.used + 1,
                    ..c.clone()
                },
                Choice {
                    used: u64::MAX,
                    ..c.clone()
                },
                Choice {
                    draws: c.draws + 1,
                    ..c.clone()
                },
                Choice {
                    draws: u32::MAX,
                    ..c.clone()
                },
                Choice {
                    refused: c.refused + 1,
                    ..c.clone()
                },
                Choice {
                    options: 4,
                    ..c.clone()
                },
                Choice {
                    options: MAX_CHOICES,
                    ..c.clone()
                },
            ];
            if c.used > u64::from(c.draws) {
                forged.push(Choice {
                    used: c.used - 1,
                    ..c.clone()
                });
            }
            if c.draws > c.refused + 1 {
                forged.push(Choice {
                    draws: c.draws - 1,
                    ..c.clone()
                });
            }
            if c.refused > 0 {
                forged.push(Choice {
                    refused: c.refused - 1,
                    ..c.clone()
                });
            }
            for f in forged {
                assert!(!verify_choice(list, s, &f).unwrap().is_empty(), "{f:?}");
            }
        }
        // The plain record of [5] is the exp one too, and the exp record of [i128::MIN, i128::MIN]
        // read as plain is refused as the plain draw refuses it.
        let s = Seed(7).stream("choice");
        let five = pick(&[int(5)], Scale::Plain, &s, 0, 64);
        assert!(verify_choice(
            &[int(5)],
            &s,
            &Choice {
                scale: Scale::Exp,
                ..five
            }
        )
        .unwrap()
        .is_empty());
        let low = [int(i128::MIN), int(i128::MIN)];
        let c = pick(&low, Scale::Exp, &s, 0, 64);
        assert_eq!(
            verify_choice(
                &low,
                &s,
                &Choice {
                    scale: Scale::Plain,
                    ..c
                }
            )
            .unwrap_err()
            .name(),
            "OutsideDomain"
        );
    }

    #[test]
    fn each_reason_and_refusal_counts_one_in_the_singular() {
        let refusal = |fields: (usize, u64, u32, u32)| {
            let (index, used, draws, refused) = fields;
            Choice::new(Scale::Plain, 3, index, 0, used, draws, refused)
                .unwrap_err()
                .to_string()
        };
        assert!(refusal((0, 1, 2, 0)).ends_with(": 1 word cannot hold 2 uniform draws"));
        assert!(refusal((0, 0, 1, 0)).ends_with(": 0 words cannot hold 1 uniform draw"));
        assert!(refusal((0, 1, 1, 1)).ends_with(": 1 round refused in 1 uniform draw"));
        let s = Seed(7).stream("choice");
        let (one, two) = ([Rational::ONE], [Rational::ONE, Rational::ONE]);
        let two_options = Choice::new(Scale::Plain, 2, 0, 0, 1, 1, 0).unwrap();
        let one_option = Choice::new(Scale::Plain, 1, 0, 0, 1, 1, 0).unwrap();
        let reasons = verify_choice(&one, &s, &two_options).unwrap();
        assert!(
            reasons.contains(&"2 options, and 1 weight".to_string()),
            "{reasons:?}"
        );
        let reasons = verify_choice(&two, &s, &one_option).unwrap();
        assert!(
            reasons.contains(&"1 option, and 2 weights".to_string()),
            "{reasons:?}"
        );
        // [1, 2, 3] needs two draws at 0: a record of one is not accepted in its counts.
        let short = Choice::new(Scale::Plain, 3, 0, 0, 1, 1, 0).unwrap();
        assert_eq!(
            verify_choice(&[1, 2, 3].map(int), &s, &short).unwrap(),
            ["from 0 no option is accepted in 1 word and 1 draw"]
        );
        // R-12 reads four words; a record of one says so in the singular.
        let s = Seed(7).stream("round");
        let r = round(r(1, (1 << 63) + 1), int(1), &s, 2);
        let forged = Rounded::new(
            *r.x(),
            *r.grid(),
            *r.low(),
            *r.high(),
            *r.chance(),
            2,
            1,
            false,
        );
        assert_eq!(
            verify_rounded(&s, &forged.unwrap()).unwrap(),
            ["the record reads 1 word, and the draw 4 words"]
        );
    }

    #[test]
    fn the_checkers_share_nothing_with_the_method() {
        // The source as it is checked out, and with a carriage return before every line feed, as
        // a checkout on Windows writes it.
        let source = include_str!("seed.rs");
        for text in [source.to_string(), source.replace('\n', "\r\n")] {
            let body = |name: &str| {
                let start = text.find(&format!("pub fn {name}")).expect("the checker");
                text[start..start + text[start..].find("\n}").expect("its end") + 2].to_string()
            };
            for (name, most) in [("verify_rounded", 70), ("verify_choice", 130)] {
                let b = body(name);
                assert!(b.lines().count() <= most, "{name}: {}", b.lines().count());
                for item in [
                    "round_onto(",
                    "choose(",
                    ".below(",
                    "share(",
                    "Draws",
                    "OP_ROUND",
                    "OP_CHOICE",
                    "outside(",
                    "Rounded::new(",
                    "Choice::new(",
                    "Self::new(",
                    "trial(",
                    "coin(",
                    "flip(",
                ] {
                    assert!(!b.contains(item), "{name} names {item}");
                }
            }
        }
    }
}
