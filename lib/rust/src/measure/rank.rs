//! `rank`: documents scored against a query by BM25, from the counts of a collection.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - RANK-BM25 BM25 relevance in fixed point, from a collection folded by its counts: [`Collection`], implemented
//!
//! **Documents arrive as term indices.** A document is the indices of its terms, in any order,
//! each once for each time it occurs. Which words are terms, which are stop words left out, and
//! how a word finds its index (a place in a `Vocabulary`, a hashed slot, a stem) is the caller's
//! (`ground::lex`); nothing language-specific is here.
//!
//! **The collection is a fold.** [`Collection`] keeps what BM25 reads of a collection and nothing
//! else: the number of documents `N`, their summed length `L` (so the average length is `L / N`),
//! and for each term the number of documents `n` that contain it. Its memory is in the distinct
//! terms. Folds add and merge: the empty collection is merge's identity, merging commutes and
//! associates, and adding a document is merging a collection of that one document, so any order
//! of the same documents gives the same collection.
//!
//! **The score** is BM25 as Robertson & Zaragoza (2009) give it, their equation 3.15 with the
//! weight of equation 3.3, summed over the query's terms: for a term of `tf` occurrences in a
//! document of length `dl`,
//!
//! ```text
//! w = log((N − n + 0.5) / (n + 0.5)) · tf / (k1·((1 − b) + b·dl/avdl) + tf),   avdl = L / N
//! ```
//!
//! A term repeated in the query counts again (their §3.5.1). The logarithm is in base 2, and each
//! term's weight is taken at `2^f` and floored, so a score is a whole number: see
//! [`Collection::bm25`] for what that floor keeps.

use std::collections::BTreeMap;

use crate::ground::num::{log2_fixed, Rational, LOG2_FRAC_BITS};
use crate::Error;

const OP: &str = "BM25";

fn refuse(reason: impl Into<String>) -> Error {
    Error::OutsideDomain {
        operation: OP,
        reason: reason.into(),
    }
}

fn overflow() -> Error {
    Error::Overflow { operation: OP }
}

/// What BM25 reads of a collection (RANK-BM25): the number of documents, their summed length, and
/// for each term the number of documents that contain it. A fold: documents are added one at a
/// time, and two collections merge into the collection of all their documents.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Collection {
    documents: u64,
    length: u64,
    containing: BTreeMap<usize, u64>,
}

impl Collection {
    /// The empty collection.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a document, given as its term indices. Refused with [`Error::Overflow`] where a count
    /// leaves `u64`.
    pub fn add(&mut self, document: &[usize]) -> Result<(), Error> {
        let length = u64::try_from(document.len()).map_err(|_| overflow())?;
        // Each term once, inserted one at a time, so the set takes memory in the distinct terms.
        let mut distinct = std::collections::BTreeSet::new();
        for t in document {
            distinct.insert(*t);
        }
        let documents = self.documents.checked_add(1).ok_or_else(overflow)?;
        let total = self.length.checked_add(length).ok_or_else(overflow)?;
        for t in &distinct {
            if self.containing.get(t) == Some(&u64::MAX) {
                return Err(overflow());
            }
        }
        for t in distinct {
            *self.containing.entry(t).or_insert(0) += 1;
        }
        (self.documents, self.length) = (documents, total);
        Ok(())
    }

    /// Merge another collection into this one: the collection of both's documents. Refused with
    /// [`Error::Overflow`] where a count leaves `u64`, and then this one is unchanged.
    pub fn merge(&mut self, other: &Collection) -> Result<(), Error> {
        let documents = self
            .documents
            .checked_add(other.documents)
            .ok_or_else(overflow)?;
        let length = self.length.checked_add(other.length).ok_or_else(overflow)?;
        for (t, n) in &other.containing {
            self.containing
                .get(t)
                .map_or(Some(*n), |m| m.checked_add(*n))
                .ok_or_else(overflow)?;
        }
        for (t, n) in &other.containing {
            *self.containing.entry(*t).or_insert(0) += n;
        }
        (self.documents, self.length) = (documents, length);
        Ok(())
    }

    /// The number of documents, `N`.
    pub fn documents(&self) -> u64 {
        self.documents
    }

    /// The documents' summed length, `L`: the average length is `L / N`.
    pub fn length(&self) -> u64 {
        self.length
    }

    /// The number of documents that contain `term`, `n`.
    pub fn containing(&self, term: usize) -> u64 {
        self.containing.get(&term).copied().unwrap_or(0)
    }

    /// The number of distinct terms in the collection.
    pub fn terms(&self) -> usize {
        self.containing.len()
    }

    /// The BM25 score of `document` for `query` (RANK-BM25), at `2^frac_bits`, both given as term
    /// indices. The document need not be in the collection; the collection gives `N`, `n` and the
    /// average length.
    ///
    /// Each occurrence of a query term `t` that occurs `tf > 0` times in the document adds
    ///
    /// ```text
    /// c = ⌊ r · tf / (k1·B + tf) ⌋,   B = (1 − b) + b·dl·N/L,   r = log2_fixed((2N − 2n + 1)/(2n + 1), f)
    /// ```
    ///
    /// which is equation 3.15 at `2^f` with `avdl = L/N` and its weight's logarithm in base 2;
    /// a term the document lacks adds 0. The weight is the paper's as printed: no `(k1 + 1)`
    /// factor, which changes no order, and negative for a term in more than half the collection.
    /// Where `b = 0` the length does not enter (`B = 1`), and where `k1 = 0` the factor is 1, so
    /// neither needs `L`.
    ///
    /// **What the floors keep.** With `R` the real score at `2^f` (each weight's logarithm exact),
    /// [`log2_fixed`] is within 2 units below `log₂·2^f`, and the factor after it lies in `(0, 1]`,
    /// so each occurrence's `c` lies in `(R_t − 3, R_t]`, and the score `S` of a query of `q ≥ 1`
    /// terms in `(R − 3q, R]`; an empty query scores 0. So where two documents' scores for the same
    /// query differ by at least `3q`, the real scores are ordered the same way, and in any base of
    /// logarithm, which only scales them.
    ///
    /// Refused with [`Error::OutsideDomain`] when the collection is empty, `k1 < 0`, `b` lies
    /// outside `[0, 1]`, `frac_bits` passes [`LOG2_FRAC_BITS`], or the collection's length is 0
    /// while the document holds a query term and `k1·b > 0`, where the average length 0 leaves `B`
    /// undefined. Refused with [`Error::Overflow`] where a product leaves `i128`: the weight's
    /// numerator is `r·tf` times the denominators of `k1`, `b` and `L`, so `k1` and `b` of small
    /// denominators (`6/5`, `3/4`) leave room for collections of billions of tokens, while one read
    /// from a double carries a denominator of `2^52` and may not.
    pub fn bm25(
        &self,
        query: &[usize],
        document: &[usize],
        k1: Rational,
        b: Rational,
        frac_bits: u32,
    ) -> Result<i128, Error> {
        if self.documents == 0 {
            return Err(refuse("a collection of no documents"));
        }
        if k1 < Rational::ZERO {
            return Err(refuse(format!("k1 = {k1}; it is at least 0")));
        }
        if b < Rational::ZERO || b > Rational::ONE {
            return Err(refuse(format!("b = {b}; it lies in [0, 1]")));
        }
        if frac_bits > LOG2_FRAC_BITS {
            return Err(refuse(format!(
                "{frac_bits} binary places; at most {LOG2_FRAC_BITS}"
            )));
        }
        // How often each query term is asked for, and how often it occurs in the document.
        let mut asked: BTreeMap<usize, (u64, u64)> = BTreeMap::new();
        for t in query {
            asked.entry(*t).or_insert((0, 0)).0 += 1;
        }
        for t in document {
            if let Some((_, tf)) = asked.get_mut(t) {
                *tf += 1;
            }
        }
        let whole = |x: u64| Rational::integer(i128::from(x));
        let dl = whole(u64::try_from(document.len()).map_err(|_| overflow())?);
        // k1·B, the same for every term: 0 where k1 = 0, k1 where b = 0, and else it needs L > 0.
        let saturation = if k1 == Rational::ZERO {
            Some(Rational::ZERO)
        } else if b == Rational::ZERO {
            Some(k1)
        } else if self.length == 0 {
            None
        } else {
            let relative = dl
                .checked_mul(&whole(self.documents))?
                .checked_div(&whole(self.length))?;
            let norm = Rational::ONE
                .checked_sub(&b)?
                .checked_add(&b.checked_mul(&relative)?)?;
            Some(k1.checked_mul(&norm)?)
        };
        let mut score: i128 = 0;
        for (t, (times, tf)) in asked {
            if tf == 0 {
                continue;
            }
            let Some(saturation) = saturation else {
                return Err(refuse(
                    "a collection of no terms, while the document holds a query term and k1·b > 0",
                ));
            };
            let n = i128::from(self.containing(t));
            let documents = i128::from(self.documents);
            let ratio = Rational::new(2 * (documents - n) + 1, 2 * n + 1)?;
            let r = Rational::integer(log2_fixed(&ratio, frac_bits)?);
            let tf = whole(tf);
            let weight = r
                .checked_mul(&tf)?
                .checked_div(&saturation.checked_add(&tf)?)?;
            let c = weight.numerator().div_euclid(weight.denominator());
            score = c
                .checked_mul(i128::from(times))
                .and_then(|x| score.checked_add(x))
                .ok_or_else(overflow)?;
        }
        Ok(score)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::seed::Seed;

    fn q(n: i128, d: i128) -> Rational {
        Rational::new(n, d).unwrap()
    }

    fn of(documents: &[&[usize]]) -> Collection {
        let mut c = Collection::new();
        for d in documents {
            c.add(d).unwrap();
        }
        c
    }

    /// The real score at `2^f`, in floating point: each weight's logarithm exact but for the float.
    fn real(c: &Collection, query: &[usize], doc: &[usize], k1: f64, b: f64, f: u32) -> f64 {
        let (n_docs, total) = (c.documents() as f64, c.length() as f64);
        let avdl = total / n_docs;
        query
            .iter()
            .map(|t| {
                let tf = doc.iter().filter(|x| *x == t).count() as f64;
                if tf == 0.0 {
                    return 0.0;
                }
                let n = c.containing(*t) as f64;
                let idf = ((n_docs - n + 0.5) / (n + 0.5)).log2();
                idf * tf / (k1 * ((1.0 - b) + b * doc.len() as f64 / avdl) + tf)
                    * f64::from(1u32 << f)
            })
            .sum()
    }

    #[test]
    fn a_collection_counts_documents_lengths_and_the_documents_holding_each_term() {
        let c = of(&[&[0, 1, 1, 2], &[1, 3], &[], &[2, 2, 2]]);
        assert_eq!((c.documents(), c.length(), c.terms()), (4, 9, 4));
        assert_eq!([0, 1, 2, 3, 4].map(|t| c.containing(t)), [1, 2, 2, 1, 0]);
        // The fold laws: any order, any split, merged, gives the same collection.
        let mut left = of(&[&[2, 2, 2], &[1, 3]]);
        let right = of(&[&[], &[0, 1, 1, 2]]);
        left.merge(&right).unwrap();
        assert_eq!(left, c);
        let mut empty = Collection::new();
        empty.merge(&c).unwrap();
        assert_eq!(empty, c);
        let mut same = c.clone();
        same.merge(&Collection::new()).unwrap();
        assert_eq!(same, c);
    }

    #[test]
    fn bm25_is_the_floor_of_each_terms_weight_as_the_paper_gives_it() {
        // N = 4, L = 9; the document [0, 1, 1, 2] has dl = 4. Term 1: n = 2, so the weight's
        // ratio is (8 − 4 + 1)/(4 + 1) = 1 and its logarithm 0. Term 0: n = 1, ratio 7/3.
        let c = of(&[&[0, 1, 1, 2], &[1, 3], &[], &[2, 2, 2]]);
        let doc = [0, 1, 1, 2];
        let (k1, b) = (q(6, 5), q(3, 4));
        let r = log2_fixed(&q(7, 3), 16).unwrap();
        // tf = 1: tf·L = 9; k1(1 − b)L = 27/10; k1·b·dl·N = 72/5; so 9 / (27/10 + 72/5 + 9).
        let den = q(27, 10)
            .checked_add(&q(72, 5))
            .unwrap()
            .checked_add(&q(9, 1))
            .unwrap();
        let c0 = Rational::integer(r)
            .checked_mul(&q(9, 1))
            .unwrap()
            .checked_div(&den)
            .unwrap();
        let expected = c0.numerator().div_euclid(c0.denominator());
        assert_eq!(c.bm25(&[0], &doc, k1, b, 16).unwrap(), expected);
        assert_eq!(c.bm25(&[1], &doc, k1, b, 16).unwrap(), 0);
        // A repeated query term counts again; a term the document lacks adds nothing.
        assert_eq!(
            c.bm25(&[0, 0, 3, 9], &doc, k1, b, 16).unwrap(),
            2 * expected
        );
        // k1 = 0: each present term weighs its logarithm alone.
        assert_eq!(c.bm25(&[0], &doc, Rational::ZERO, b, 16).unwrap(), r);
        // A term in more than half the collection weighs below 0: n = 3 of N = 4.
        let most = of(&[&[5], &[5], &[5], &[6]]);
        assert!(most.bm25(&[5], &[5], k1, b, 16).unwrap() < 0);
        assert_eq!(c.bm25(&[], &doc, k1, b, 16).unwrap(), 0);
    }

    #[test]
    fn bm25_refuses_what_it_cannot_define() {
        let c = of(&[&[0, 1]]);
        let (k1, b) = (q(6, 5), q(3, 4));
        for (k1, b, f) in [
            (q(-1, 2), b, 16),
            (k1, q(-1, 4), 16),
            (k1, q(5, 4), 16),
            (k1, b, LOG2_FRAC_BITS + 1),
        ] {
            assert!(matches!(
                c.bm25(&[0], &[0], k1, b, f),
                Err(Error::OutsideDomain { .. })
            ));
        }
        assert!(matches!(
            Collection::new().bm25(&[0], &[0], k1, b, 16),
            Err(Error::OutsideDomain { .. })
        ));
        // A collection of no terms: the average length is 0, so B is defined only where b = 0, and
        // k1 = 0 needs no B.
        let blank = of(&[&[], &[]]);
        assert_eq!(blank.bm25(&[0], &[], k1, b, 16).unwrap(), 0);
        assert!(matches!(
            blank.bm25(&[0], &[0], k1, b, 16),
            Err(Error::OutsideDomain { .. })
        ));
        let r = log2_fixed(&q(5, 1), 16).unwrap();
        assert_eq!(blank.bm25(&[0], &[0], Rational::ZERO, b, 16).unwrap(), r);
        assert_eq!(
            blank.bm25(&[0], &[0], q(1, 1), Rational::ZERO, 16).unwrap(),
            r.div_euclid(2)
        );
        // Small denominators leave room: a collection of over 2^37 tokens in over 2^34 documents.
        let mut big = of(&[
            &[0, 1, 2, 3, 4, 5, 6, 7],
            &[8, 9, 10, 11, 12, 13, 14, 15],
            &[0, 1],
        ]);
        let doc = [0, 1, 0, 1, 2];
        for _ in 0..33 {
            let twin = big.clone();
            big.merge(&twin).unwrap();
        }
        big.add(&doc).unwrap();
        assert!(big.length() > 1 << 37 && big.documents() > 1 << 34);
        assert!(big.bm25(&[0, 1, 2, 9], &doc, k1, b, 16).is_ok());
        // A k1 read from a double, 1.2 as the double holds it, carries 2^52 and can leave i128.
        let double = q(5_404_319_552_844_595, 4_503_599_627_370_496);
        assert!(matches!(
            big.bm25(
                &[0, 1, 2, 9],
                &doc,
                double,
                q(3_152_519_739_159_347, 4_503_599_627_370_496),
                48
            ),
            Err(Error::Overflow { .. })
        ));
    }

    #[test]
    fn bm25_lies_within_three_units_a_query_term_below_the_real_score() {
        let mut seed = Seed(88).stream("bm25");
        for _ in 0..300 {
            let terms = 1 + seed.below(12).unwrap() as usize;
            let docs: Vec<Vec<usize>> = (0..1 + seed.below(20).unwrap())
                .map(|_| {
                    (0..seed.below(30).unwrap())
                        .map(|_| seed.below(terms as u64).unwrap() as usize)
                        .collect()
                })
                .collect();
            let mut c = Collection::new();
            for d in &docs {
                c.add(d).unwrap();
            }
            if c.length() == 0 {
                continue;
            }
            let query: Vec<usize> = (0..1 + seed.below(6).unwrap())
                .map(|_| seed.below(terms as u64 + 2).unwrap() as usize)
                .collect();
            let k1 = q(seed.below(21).unwrap() as i128, 10);
            let b = q(seed.below(5).unwrap() as i128, 4);
            let (k1f, bf) = (
                k1.numerator() as f64 / k1.denominator() as f64,
                b.numerator() as f64 / b.denominator() as f64,
            );
            // The collection's documents, and one from outside it.
            let outside: Vec<usize> = (0..seed.below(30).unwrap())
                .map(|_| seed.below(terms as u64 + 2).unwrap() as usize)
                .collect();
            for d in docs.iter().chain([&outside]) {
                let s = c.bm25(&query, d, k1, b, 16).unwrap() as f64;
                let r = real(&c, &query, d, k1f, bf, 16);
                let slack = 1e-6 * r.abs().max(1.0);
                assert!(s <= r + slack, "{s} above {r}");
                assert!(
                    s > r - 3.0 * query.len() as f64 - slack,
                    "{s} far below {r}"
                );
            }
        }
    }
}
