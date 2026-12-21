//! `seed`: one seed, named substreams.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - SEED-STREAMS one seed, named substreams: [`Seed::stream`], [`Seed`], [`Stream`], implemented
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
