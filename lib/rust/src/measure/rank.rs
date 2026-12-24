//! `rank`: documents scored against a query by BM25, from the counts of a collection, the nodes of
//! weighted rows by personalised PageRank, and a ranking measured by the gains of its documents.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - RANK-BM25 BM25 relevance in fixed point, from a collection folded by its counts: [`Collection`], implemented
//! - RANK-PAGERANK personalised PageRank's top k, its order proved or given as groups: [`pagerank`], [`PageRank`], implemented
//! - RANK-PRECISION-AT-K the share of a ranking's first k places that hold a relevant document: [`precision_at_k`], implemented
//! - RANK-AVERAGE-PRECISION average precision, exact where it fits and always enclosed: [`average_precision`], [`AveragePrecision`], implemented
//! - RANK-DCG cumulated gain, and discounted cumulated gain enclosed: [`cumulated_gain`], [`discounted_cumulated_gain`], implemented
//! - RANK-NDCG cumulated gains over the ideal's, from a recall base: [`normalized_cumulated_gain`], [`normalized_discounted_cumulated_gain`], implemented
//! - RANK-COLLECTION-BYTES a collection's counts as ledger fields: [`Collection::bytes`], [`Collection::read`], [`Collection::digest`], [`collection_bytes`], [`collection_digest`], [`collection_read`], implemented
//! - RANK-MATCH the best match as one tie group or none, its lead proved: [`Match`], [`best_match`], [`match_terms`], [`match_slack`], [`verify_match`], [`MAX_MATCH_DOCUMENTS`], [`MAX_MATCH_QUERY`], [`MAX_MATCH_CELLS`], implemented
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
//!
//! **PageRank** ranks the nodes of weighted rows ([`crate::ground::graph::Rows`]) by where a walk
//! spends its time when at each step it follows an edge with probability `d`, in proportion to the
//! edge's share of its row, and restarts from a distribution `v` otherwise:
//!
//! ```text
//! π = d·π·P + (1 − d)·v,   so   π = (1 − d)·v·(I − dP)⁻¹
//! ```
//!
//! In this form it is Haveliwala's equation 5 (2002), with `α = 1 − d` and `p = v`. The walk is
//! Page, Brin, Motwani & Winograd's (1998): their source of rank `E` (Definition 1) is `v` here,
//! and a single page for their personalised PageRank (§6); Brin & Page (1998) take `d` near 0.85.
//! It is computed, as they compute it, by iterating from `v`. Three departures:
//! an edge's share is its weight over its row's total, not one over the row's length; a row of no
//! weight passes nothing on, so what reaches it leaves the walk (no self-link is added and nothing
//! is re-injected) and `π` sums to at most 1; and the iteration stops when the order of the top
//! `k` is proved, not when a step falls below a tolerance.
//!
//! **The proof** (own): for any `x`, the residual `r = (1 − d)·v + d·x·P − x` gives
//! `π − x = r·(I − dP)⁻¹ = Σ dᵏ·r·Pᵏ`, and no row of `P` sums past 1, so every `|π_u − x_u|` is at
//! most `‖r‖₁ / (1 − d)`. Iterating, the residual of `x_t` is `x_{t+1} − x_t`, so the bound is
//! read from each step for free; the one judged is computed again in outward-rounded intervals
//! ([`crate::ground::num::Interval`]) for the exact shares and `d`, so it holds for them and not
//! only for their doubles. Two nodes are in order when their estimates differ by more than twice
//! that radius; nodes that are not are given together as a group, and an exact tie, as twins in
//! the rows give, is never broken by rounding.
//!
//! **A ranking is measured by its gains**: one whole number a document, in rank order, the
//! caller's judgement of it (their levels 0 to 3 are an example); a document is relevant when its
//! gain is above 0. Precision at a cut-off and average precision are as Harman (1994, §4.2) and
//! the TREC appendix "Common Evaluation Measures" (NIST, 2007) give them, the earliest records of
//! them read; neither names an origin. Cumulated gain and its discounted form are Järvelin &
//! Kekäläinen's (2000), the discount as their 2002 paper changed it, and the normalized forms that
//! paper's, over the ideal ranking of a recall base. Every value is exact or enclosed: a fraction,
//! or an interval of doubles that holds the real value.

use std::collections::BTreeMap;

use crate::ground::graph::{distribution, groups, Rows};
use crate::ground::num::{
    enclose_quotient, log2_fixed, next_down, next_up, Interval, Rational, LOG2_FRAC_BITS,
};
use crate::ground::text::{field, hex, sha256, Fields};
use crate::Error;

const OP: &str = "BM25";
const OP_BYTES: &str = "a collection read from bytes";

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
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::measure::rank::Collection;
///
/// // Documents as term indices.
/// let docs: [&[usize]; 3] = [&[0, 1, 1], &[1, 2], &[2, 2, 3]];
/// let mut c = Collection::new();
/// for d in docs {
///     c.add(d)?;
/// }
/// assert_eq!((c.documents(), c.length(), c.containing(2)), (3, 8, 2));
/// // k1 = 6/5, b = 3/4, at 2^16; the two best for the query [0].
/// let top = c.rank(&[0], docs, Rational::new(6, 5)?, Rational::new(3, 4)?, 16, 2)?;
/// assert_eq!(top[0].0, 0); // only document 0 holds term 0
/// assert!(top[0].1 > 0 && top[1].1 == 0);
/// # Ok::<(), fastwsp::Error>(())
/// ```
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

    /// The collection as ledger fields (RANK-COLLECTION-BYTES), each `<name> SP <byte length> LF
    /// <value> LF`, in this order: `record collection`; `documents`, the number of documents;
    /// `length`, their summed length; and one `term` for each term held, ascending by its index,
    /// as `<index> SP <documents that contain it>`. Two collections are equal exactly when their
    /// bytes are, so a collection begun in one place is written, carried and gone on with in
    /// another: [`Collection::read`] reads the bytes back.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::measure::rank::Collection;
    ///
    /// let docs: [&[usize]; 3] = [&[0, 1, 1], &[1, 2], &[2, 2, 3]];
    /// let mut whole = Collection::new();
    /// for d in docs {
    ///     whole.add(d)?;
    /// }
    /// assert_eq!(
    ///     whole.bytes(),
    ///     b"record 10\ncollection\ndocuments 1\n3\nlength 1\n8\n\
    ///       term 3\n0 1\nterm 3\n1 2\nterm 3\n2 2\nterm 3\n3 1\n"
    /// );
    /// // Begun here, written, read elsewhere and gone on with: the same collection.
    /// let mut begun = Collection::new();
    /// begun.add(docs[0])?;
    /// let mut carried = Collection::read(&begun.bytes())?;
    /// carried.add(docs[1])?;
    /// carried.add(docs[2])?;
    /// assert_eq!(carried, whole);
    /// assert_eq!(carried.digest(), whole.digest());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = field("record", "collection");
        out.extend(field("documents", &self.documents.to_string()));
        out.extend(field("length", &self.length.to_string()));
        for (term, documents) in &self.containing {
            out.extend(field("term", &format!("{term} {documents}")));
        }
        out
    }

    /// The SHA-256 of [`Collection::bytes`], in lowercase hex: the collection's name in a
    /// record.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::measure::rank::Collection;
    ///
    /// assert_eq!(
    ///     Collection::new().digest(),
    ///     "c77fa2969c5441642f5ad9f13d2843b3612f36dc6cdd5dba2e6feafcaaf66432"
    /// );
    /// ```
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }

    /// A collection read back from [`Collection::bytes`]: the same collection, which writes the
    /// same bytes and goes on taking documents. It reads the bytes alone and trusts none of
    /// them: the fields in their order, each one's place, its numbers and the order of the
    /// terms; then what a collection's own counting keeps across them; and last that the
    /// collection read writes back to exactly these bytes.
    ///
    /// # Errors
    ///
    /// [`Error::OutsideDomain`], naming the first field that does not read: bytes that are not
    /// ledger fields; a field missing, out of place or past the end; a number that does not
    /// read, or a term's index past what the platform holds; terms out of order or twice; a
    /// term in no document, or in more documents than there are; terms that hold more than the
    /// summed length; a length where there is no document; and bytes that are not the one
    /// canonical spelling.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::measure::rank::Collection;
    ///
    /// let bytes = b"record 10\ncollection\ndocuments 1\n3\nlength 1\n8\nterm 3\n0 1\nterm 3\n1 2\n";
    /// let c = Collection::read(bytes)?;
    /// assert_eq!((c.documents(), c.length(), c.containing(1)), (3, 8, 2));
    /// // Four documents of three cannot hold a term: refused.
    /// let forged = b"record 10\ncollection\ndocuments 1\n3\nlength 1\n8\nterm 3\n0 4\n";
    /// assert!(Collection::read(forged).is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn read(bytes: &[u8]) -> Result<Self, Error> {
        let mut f = Fields::of(bytes, OP_BYTES)?;
        f.header("collection")?;
        let documents: u64 = f.number("documents")?;
        let length: u64 = f.number("length")?;
        let mut containing: BTreeMap<usize, u64> = BTreeMap::new();
        let mut held: u128 = 0;
        while let Some(value) = f.maybe("term") {
            let read = value
                .split_once(' ')
                .and_then(|(term, n)| term.parse::<usize>().ok().zip(n.parse::<u64>().ok()));
            let Some((term, n)) = read else {
                return Err(f.unread(format!(
                    "`term` is not an index and a number of documents: {value:?}"
                )));
            };
            if containing
                .last_key_value()
                .is_some_and(|(last, _)| *last >= term)
            {
                return Err(f.unread(format!("the term {term} is out of order or twice")));
            }
            held += u128::from(n);
            containing.insert(term, n);
        }
        f.end()?;
        if let Some((term, n)) = containing.iter().find(|(_, n)| **n == 0 || **n > documents) {
            return Err(f.unread(format!(
                "the term {term} is in {n} of {documents} documents"
            )));
        }
        if held > u128::from(length) {
            return Err(f.unread(format!(
                "`length` is {length}; the terms' documents hold at least {held} terms"
            )));
        }
        if documents == 0 && length != 0 {
            return Err(f.unread(format!("`length` is {length} where there is no document")));
        }
        let collection = Self {
            documents,
            length,
            containing,
        };
        f.written_back(&collection.bytes(), bytes)?;
        Ok(collection)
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
        let mut scorer = Scorer::new(self, query, k1, b, frac_bits)?;
        scorer.score(document)
    }

    /// The documents ranked for `query` by their BM25 scores (RANK-BM25): the `top` of highest
    /// score, each `(index, score)`, its index in `documents` and its score the one
    /// [`Collection::bm25`] gives it, the highest first and, among equal scores, the lowest index
    /// first. `top` at or past the number of documents ranks them all; a document without a query
    /// term scores 0 and is ranked with the rest. `documents` is any iterator of documents, each
    /// scored as it comes and then let go, so they need not all be held at once.
    ///
    /// The order is of the scores as computed, each within `3q` below the real one for a query of
    /// `q` terms (see [`Collection::bm25`]), so where two documents' scores differ by at least
    /// `3q` the real scores are in the same order; nearer than that, the order is the computed
    /// one's, and a tie goes to the lower index, so the same collection, query and documents
    /// always give the same ranking. Each query term's logarithm is taken once for the whole
    /// ranking, and only the `top` are held while the documents are scored.
    ///
    /// Refused as [`Collection::bm25`] refuses, the parameters checked even where there are no
    /// documents, and a document's refusal is the ranking's: every document is scored, whatever
    /// `top` is.
    pub fn rank<I>(
        &self,
        query: &[usize],
        documents: I,
        k1: Rational,
        b: Rational,
        frac_bits: u32,
        top: usize,
    ) -> Result<Vec<(usize, i128)>, Error>
    where
        I: IntoIterator,
        I::Item: AsRef<[usize]>,
    {
        use std::cmp::Reverse;
        use std::collections::BinaryHeap;
        let mut scorer = Scorer::new(self, query, k1, b, frac_bits)?;
        let documents = documents.into_iter();
        // The `top` best so far, the worst on top: better is a higher score, then a lower index.
        let mut best: BinaryHeap<Reverse<(i128, Reverse<usize>)>> = BinaryHeap::new();
        best.try_reserve_exact(top.min(documents.size_hint().0).saturating_add(1))
            .map_err(|_| overflow())?;
        // Every document is scored, whatever `top` is, so a document `bm25` refuses is refused here.
        for (i, document) in documents.enumerate() {
            let score = scorer.score(document.as_ref())?;
            if best.len() == best.capacity() {
                best.try_reserve(1).map_err(|_| overflow())?;
            }
            best.push(Reverse((score, Reverse(i))));
            if best.len() > top {
                best.pop();
            }
        }
        // Ascending by `Reverse(key)` is descending by key: the best first.
        Ok(best
            .into_sorted_vec()
            .into_iter()
            .map(|Reverse((score, Reverse(i)))| (i, score))
            .collect())
    }
}

/// BM25 for one query against one collection, its parameters checked once: what each document's
/// score shares, and each query term's weight `r` as the first document that holds it asks for it.
struct Scorer<'c> {
    collection: &'c Collection,
    /// Each distinct query term, ascending, with the times the query asks for it and its `r`
    /// once computed.
    asked: Vec<(usize, u64, Option<i128>)>,
    k1: Rational,
    b: Rational,
    frac_bits: u32,
}

impl<'c> Scorer<'c> {
    fn new(
        collection: &'c Collection,
        query: &[usize],
        k1: Rational,
        b: Rational,
        frac_bits: u32,
    ) -> Result<Self, Error> {
        if collection.documents == 0 {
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
        // How often each query term is asked for.
        let mut times: BTreeMap<usize, u64> = BTreeMap::new();
        for t in query {
            *times.entry(*t).or_insert(0) += 1;
        }
        Ok(Self {
            collection,
            asked: times.into_iter().map(|(t, n)| (t, n, None)).collect(),
            k1,
            b,
            frac_bits,
        })
    }

    /// The score of one document, as [`Collection::bm25`] defines it.
    fn score(&mut self, document: &[usize]) -> Result<i128, Error> {
        let c = self.collection;
        // How often each query term occurs in the document.
        let mut tfs = vec![0u64; self.asked.len()];
        for t in document {
            if let Ok(k) = self.asked.binary_search_by_key(t, |a| a.0) {
                tfs[k] += 1;
            }
        }
        let whole = |x: u64| Rational::integer(i128::from(x));
        let dl = whole(u64::try_from(document.len()).map_err(|_| overflow())?);
        let (k1, b) = (self.k1, self.b);
        // k1·B, the same for every term: 0 where k1 = 0, k1 where b = 0, and else it needs L > 0.
        let saturation = if k1 == Rational::ZERO {
            Some(Rational::ZERO)
        } else if b == Rational::ZERO {
            Some(k1)
        } else if c.length == 0 {
            None
        } else {
            let relative = dl
                .checked_mul(&whole(c.documents))?
                .checked_div(&whole(c.length))?;
            let norm = Rational::ONE
                .checked_sub(&b)?
                .checked_add(&b.checked_mul(&relative)?)?;
            Some(k1.checked_mul(&norm)?)
        };
        let mut score: i128 = 0;
        for ((t, times, weight), tf) in self.asked.iter_mut().zip(tfs) {
            if tf == 0 {
                continue;
            }
            let Some(saturation) = saturation else {
                return Err(refuse(
                    "a collection of no terms, while the document holds a query term and k1·b > 0",
                ));
            };
            let r = match weight {
                Some(r) => *r,
                None => {
                    let n = i128::from(c.containing(*t));
                    let documents = i128::from(c.documents);
                    let ratio = Rational::new(2 * (documents - n) + 1, 2 * n + 1)?;
                    *weight.insert(log2_fixed(&ratio, self.frac_bits)?)
                }
            };
            let tf = whole(tf);
            let w = Rational::integer(r)
                .checked_mul(&tf)?
                .checked_div(&saturation.checked_add(&tf)?)?;
            let c = w.numerator().div_euclid(w.denominator());
            score = c
                .checked_mul(i128::from(*times))
                .and_then(|x| score.checked_add(x))
                .ok_or_else(overflow)?;
        }
        Ok(score)
    }
}

const PAGERANK: &str = "PageRank";

/// Personalised PageRank's highest nodes, each order proved or given as a group (RANK-PAGERANK):
/// the estimates the iteration reached, the radius proved around every one of them, and the top
/// `k` as groups. [`pagerank`]'s example reads one.
#[derive(Clone, Debug, PartialEq)]
pub struct PageRank {
    estimate: Vec<f64>,
    radius: f64,
    groups: Vec<Vec<usize>>,
    steps: u32,
}

impl PageRank {
    /// The top `k` in order, as groups: every member of a group is proved above every member of
    /// the groups after it. Inside a group, nodes are given by estimate, a tie to the lower index,
    /// and each is within twice the radius of the one before it (an exact tie or a difference too
    /// small to prove), so their order is not proved. The last group runs on past the `k`-th node
    /// for as long as each next node is within twice the radius of the one before it, so it can
    /// hold more than `k` nodes in all, and every node left out is proved below every node given.
    pub fn groups(&self) -> &[Vec<usize>] {
        &self.groups
    }

    /// True when every group is one node: the order of the top `k`, and that they are the top `k`,
    /// are proved.
    pub fn decided(&self) -> bool {
        self.groups.iter().all(|g| g.len() == 1)
    }

    /// The radius proved around every estimate: each node's PageRank lies within it.
    pub fn radius(&self) -> f64 {
        self.radius
    }

    /// Node `v`'s estimate: 0 from `n` on.
    pub fn estimate(&self, v: usize) -> f64 {
        self.estimate.get(v).copied().unwrap_or(0.0)
    }

    /// Every node's estimate.
    pub fn estimates(&self) -> &[f64] {
        &self.estimate
    }

    /// The steps the iteration took.
    pub fn steps(&self) -> u32 {
        self.steps
    }
}

/// The personalised PageRank of `restart` over `rows`, `x = d·x·P + (1 − d)·v`, its top `k`
/// proved in order or given as groups (RANK-PAGERANK).
///
/// `restart` is `v`: pairs `(node, weight)` of exact non-negative weights summing to 1, repeated
/// nodes adding. From `x₀ = v` it iterates in doubles. Each step's change `δ` bounds the new
/// iterate's distance from the PageRank by `d·δ / (1 − d)`; when that bound separates the top
/// `k + 1`, or `δ` stops falling, or `max_steps` are taken, the residual of the iterate is
/// computed in outward-rounded intervals, for the exact shares and `d`, and the order is judged
/// with the radius it proves. A judgement the running bound asked for that does not decide is
/// made once more when the iteration ends, so the residual is computed at most twice. Refused: `d` outside `(0, 1)`, a node not below `n`, a negative
/// weight, weights not summing to 1.
///
/// # Example
///
/// ```
/// use fastwsp::ground::graph::Rows;
/// use fastwsp::ground::num::Rational;
/// use fastwsp::measure::rank::pagerank;
///
/// // 0 points to 1 and 2 alike; each points back to 0, and 1 to 3 as well.
/// let rows = Rows::from_counts(4, &[(0, 1, 1), (0, 2, 1), (1, 0, 1), (1, 3, 1), (2, 0, 1)])?;
/// let (from_0, d) = ([(0, Rational::ONE)], Rational::new(17, 20)?);
/// // 1 and 2 are reached alike, so their PageRanks are equal: one group, never split.
/// let pr = pagerank(&rows, &from_0, &d, 2, 1000)?;
/// assert_eq!(pr.groups(), &[vec![0], vec![1, 2]]);
/// assert!(!pr.decided());
/// // 0 is proved first, and 3 last of all.
/// let pr = pagerank(&rows, &from_0, &d, 4, 1000)?;
/// assert_eq!(pr.groups(), &[vec![0], vec![1, 2], vec![3]]);
/// assert!(pr.estimate(3) + pr.radius() < pr.estimate(2) - pr.radius());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn pagerank(
    rows: &Rows,
    restart: &[(usize, Rational)],
    d: &Rational,
    k: usize,
    max_steps: u32,
) -> Result<PageRank, Error> {
    let n = rows.nodes();
    if d.numerator() <= 0 || d.numerator() >= d.denominator() {
        return Err(Error::OutsideDomain {
            operation: PAGERANK,
            reason: format!("the damping {d} is outside (0, 1)"),
        });
    }
    let v = distribution(PAGERANK, n, restart)?;
    let one_minus = Rational::ONE.checked_sub(d)?;
    let (df, rf) = (d.to_f64(), one_minus.to_f64());
    let base: Vec<(usize, f64)> = v.iter().map(|(u, w)| (*u, rf * w.to_f64())).collect();
    let mut x = vec![0.0f64; n];
    for (u, w) in &v {
        x[*u] = w.to_f64();
    }
    let mut next = vec![0.0f64; n];
    let mut order: Vec<usize> = Vec::new();
    let (mut steps, mut last, mut judged) = (0u32, f64::INFINITY, false);
    while steps < max_steps {
        step(rows, &x, &mut next, df, &base);
        let delta: f64 = x.iter().zip(&next).map(|(a, b)| (a - b).abs()).sum();
        std::mem::swap(&mut x, &mut next);
        steps += 1;
        if delta == 0.0 || delta >= last {
            break; // the iteration has reached the doubles' noise
        }
        last = delta;
        if !judged && top_separated(&x, k, 2.0 * (df * delta / rf), &mut order) {
            let pr = judge(rows, x.clone(), &v, d, &one_minus, k, steps)?;
            if pr.decided() {
                return Ok(pr);
            }
            judged = true; // the bound and the proof disagree: iterate on, judge once at the end
        }
    }
    judge(rows, x, &v, d, &one_minus, k, steps)
}

/// One step, `next = d·x·P + (1 − d)·v`, in doubles.
fn step(rows: &Rows, x: &[f64], next: &mut [f64], d: f64, base: &[(usize, f64)]) {
    next.fill(0.0);
    let (targets, shares) = (rows.targets(), rows.shares());
    for (u, &xu) in x.iter().enumerate() {
        if xu == 0.0 {
            continue;
        }
        let m = d * xu;
        let span = rows.span(u);
        for (&t, &share) in targets[span.clone()].iter().zip(&shares[span]) {
            next[t as usize] += m * share;
        }
    }
    for &(u, b) in base {
        next[u] += b;
    }
}

/// True when every two neighbours among the highest `k + 1` differ by more than `gap`.
fn top_separated(x: &[f64], k: usize, gap: f64, order: &mut Vec<usize>) -> bool {
    let m = k.saturating_add(1).min(x.len());
    if m < 2 {
        return true;
    }
    if m <= SCAN {
        // One pass, keeping the highest m in order: most nodes are turned away by one comparison.
        order.clear();
        for (i, &xi) in x.iter().enumerate() {
            if order.len() == m {
                if xi <= x[order[m - 1]] {
                    continue; // an equal value goes to the lower index, already kept
                }
                order.pop();
            }
            let at = order.partition_point(|&j| x[j] >= xi);
            order.insert(at, i);
        }
    } else {
        let by = |a: &usize, b: &usize| x[*b].total_cmp(&x[*a]).then(a.cmp(b));
        order.clear();
        order.extend(0..x.len());
        if m < order.len() {
            order.select_nth_unstable_by(m - 1, by);
        }
        order.truncate(m);
        order.sort_unstable_by(by);
    }
    order.windows(2).all(|w| next_down(x[w[0]] - x[w[1]]) > gap)
}

/// Up to this many highest are kept by one pass, past it by selection.
const SCAN: usize = 64;

/// The radius proved around `x`, and the top `k` as groups by it.
fn judge(
    rows: &Rows,
    x: Vec<f64>,
    v: &[(usize, Rational)],
    d: &Rational,
    one_minus: &Rational,
    k: usize,
    steps: u32,
) -> Result<PageRank, Error> {
    let radius = residual(rows, &x, v, d, one_minus)?;
    let mut order: Vec<usize> = (0..x.len()).collect();
    order.sort_unstable_by(|&a, &b| x[b].total_cmp(&x[a]).then(a.cmp(&b)));
    let gap = 2.0 * radius;
    let groups = groups(&order, k, |a, b| next_down(x[a] - x[b]) > gap);
    Ok(PageRank {
        estimate: x,
        radius,
        groups,
        steps,
    })
}

/// `‖r‖₁ / (1 − d)` rounded up, `r = (1 − d)·v + d·x·P − x` computed in outward-rounded intervals
/// for the exact shares and `d`. Since `π − x = r·(I − dP)⁻¹ = Σ dᵏ·r·Pᵏ` and no row's shares sum
/// past 1, every `|π_u − x_u|` is at most `‖r‖₁ / (1 − d)`.
fn residual(
    rows: &Rows,
    x: &[f64],
    v: &[(usize, Rational)],
    d: &Rational,
    one_minus: &Rational,
) -> Result<f64, Error> {
    let ends = |r: &Rational| {
        let i = Interval::of(r);
        (i.lo(), i.hi())
    };
    let (targets, weights, shares) = (rows.targets(), rows.weights(), rows.shares());
    let mut flow = vec![(0.0f64, 0.0f64); x.len()];
    for (u, &xu) in x.iter().enumerate() {
        if xu == 0.0 {
            continue;
        }
        let total = rows.total(u);
        for e in rows.span(u) {
            let t = targets[e] as usize;
            flow[t] = Interval::add_scaled(flow[t], xu, share_ends(weights[e], total, shares[e]))?;
        }
    }
    let (dd, om) = (ends(d), ends(one_minus));
    let mut at = v.iter().peekable();
    let mut norm = 0.0f64;
    for (u, &xu) in x.iter().enumerate() {
        let mut r = Interval::product(dd, flow[u])?;
        if let Some((_, w)) = at.next_if(|(node, _)| *node == u) {
            r = Interval::sum(r, Interval::product(om, ends(w))?)?;
        }
        r = Interval::sum(r, (-xu, -xu))?;
        norm = next_up(norm + r.0.abs().max(r.1.abs()));
    }
    Ok(next_up(norm / om.0))
}

/// Two doubles around `weight / total`, given `share`, the double the rows hold for it.
fn share_ends(weight: u64, total: u128, share: f64) -> (f64, f64) {
    const EXACT: u64 = 1 << 53;
    if u128::from(weight) == total {
        (1.0, 1.0)
    } else if weight <= EXACT && total <= u128::from(EXACT) {
        // Both are doubles exactly, so `share` is their quotient rounded once.
        (next_down(share), next_up(share))
    } else {
        // Three roundings, each within half a unit: four units each side hold them.
        let (mut lo, mut hi) = (share, share);
        for _ in 0..4 {
            (lo, hi) = (next_down(lo), next_up(hi));
        }
        (lo, hi)
    }
}

const MEASURE: &str = "a ranking measure";

fn refuse_measure(reason: impl Into<String>) -> Error {
    Error::OutsideDomain {
        operation: MEASURE,
        reason: reason.into(),
    }
}

/// The precision of a ranking after its first `k` documents (RANK-PRECISION-AT-K): the relevant
/// among them, over `k`, exactly. `gains` are the ranked documents' gains, the caller's whole
/// numbers in rank order, and a document is relevant when its gain is above 0. A ranking shorter
/// than `k` counts its missing places as not relevant, so precision at `k` divides by `k` for
/// every ranking.
///
/// It is the precision after a document cut-off that the TREC overviews average across topics:
/// Harman (1994, §4.2) gives it after 100 documents, and the TREC appendix "Common Evaluation
/// Measures" at several cut-offs; neither names an origin.
///
/// Refused with [`Error::OutsideDomain`] when `k` is 0.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::measure::rank::precision_at_k;
///
/// // Järvelin & Kekäläinen's (2000) gain vector: 3 of the first 5 are relevant.
/// let g = [3, 2, 3, 0, 0, 1, 2, 2, 3, 0];
/// assert_eq!(precision_at_k(&g, 5)?, Rational::new(3, 5)?);
/// assert_eq!(precision_at_k(&g, 20)?, Rational::new(7, 20)?); // the missing 10 are not relevant
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn precision_at_k(gains: &[u64], k: usize) -> Result<Rational, Error> {
    if k == 0 {
        return Err(refuse_measure(
            "k is 0: there is no precision after no documents",
        ));
    }
    let relevant = gains.iter().take(k).filter(|&&g| g > 0).count();
    Rational::new(relevant as i128, k as i128)
}

/// The average precision of a ranking ([`average_precision`]): exact where its fraction fits in
/// `i128`, and always an interval of doubles that holds it.
#[derive(Clone, Debug, PartialEq)]
pub struct AveragePrecision {
    exact: Option<Rational>,
    bounds: Interval,
    relevant_retrieved: u64,
    over: u64,
}

impl AveragePrecision {
    /// The average precision exactly, or `None` where its fraction, or a partial sum of it, does
    /// not fit in `i128`. The denominators of the precisions multiply: 24 relevant documents at
    /// ranks 11 to 89 already pass it, and on random rankings of 1,000 documents it mostly does
    /// not fit.
    pub fn exact(&self) -> Option<Rational> {
        self.exact
    }

    /// An interval of doubles that holds the average precision, at any length: each precision
    /// taken at `2^s` and floored, the floors counted, `s` as fine as the sum allows, at least 61.
    /// On a ranking of fewer than `2^30` documents it is a few units in the last place wide,
    /// however small the average precision.
    pub fn bounds(&self) -> Interval {
        self.bounds
    }

    /// The relevant documents in the ranking.
    pub fn relevant_retrieved(&self) -> u64 {
        self.relevant_retrieved
    }

    /// What the sum was divided by: the relevant documents retrieved, or the recall base given.
    pub fn over(&self) -> u64 {
        self.over
    }
}

/// The average precision of a ranking (RANK-AVERAGE-PRECISION): the precision after each relevant
/// document, summed, over the relevant documents retrieved when `recall_base` is `None`, or over
/// `recall_base`, every relevant document of the topic, when it is given, a relevant document not
/// retrieved counting precision 0. `gains` are as for [`precision_at_k`].
///
/// Harman (1994, §4.2) averages over the relevant documents retrieved; the TREC appendix "Common
/// Evaluation Measures" over all the relevant documents. Neither names an origin.
///
/// **Exact and certified.** The sum of the precisions is a fraction whose denominator grows with
/// the ranks of the relevant documents, past `i128` on rankings of a hundred documents already;
/// [`AveragePrecision::exact`] gives it where it fits. Each precision `j/i`, the `j`-th relevant
/// document at rank `i`, is also taken at `2^s` and floored, `S` the sum of the floors and `c`
/// the number that were not exact, so the real sum at `2^s` lies in `[S, S + c]`; `s` is
/// `125 − bits(m)` for `m` relevant documents, so the sum fits 126 bits. Its ends over `R` are
/// floored and ceiled, and [`AveragePrecision::bounds`] encloses them over `2^s` outward in
/// doubles: its width is below `(m + 2) · 2^-s / R`, at most `3n · 2^-s` of the value for a
/// ranking of `n` documents.
///
/// Refused with [`Error::OutsideDomain`] when no recall base is given and no relevant document
/// was retrieved, when the recall base is 0, or when it is below the relevant documents
/// retrieved.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::measure::rank::average_precision;
///
/// // The TREC appendix's example: relevant at ranks 1, 2, 4 and 7, four relevant in all.
/// let g = [1, 1, 0, 1, 0, 0, 1];
/// let ap = average_precision(&g, Some(4))?;
/// assert_eq!(ap.exact(), Some(Rational::new(93, 112)?)); // (1 + 1 + 3/4 + 4/7) / 4
/// assert!(ap.bounds().contains(&Rational::new(93, 112)?));
/// // A fifth relevant document never retrieved.
/// assert_eq!(average_precision(&g, Some(5))?.exact(), Some(Rational::new(93, 140)?));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn average_precision(
    gains: &[u64],
    recall_base: Option<u64>,
) -> Result<AveragePrecision, Error> {
    let over = || Error::Overflow { operation: MEASURE };
    // Each precision j/i is at most 1, so with m relevant documents the floors at 2^s sum to at
    // most m · 2^s ≤ 2^125 when s = 125 − bits(m): never below 61, and 124 for one document.
    let m = gains.iter().filter(|&&g| g > 0).count() as u64;
    let s = 125 - (64 - m.leading_zeros());
    let (mut relevant, mut floors, mut inexact) = (0u64, 0u128, 0u128);
    let mut exact = Some(Rational::ZERO);
    for (rank, &g) in gains.iter().enumerate() {
        if g == 0 {
            continue;
        }
        relevant += 1;
        let i = rank as u128 + 1;
        let scaled = u128::from(relevant) << s;
        floors += scaled / i;
        inexact += u128::from(!scaled.is_multiple_of(i));
        exact = exact.and_then(|sum| {
            let p = Rational::new(i128::from(relevant), i as i128).ok()?;
            sum.checked_add(&p).ok()
        });
    }
    let r = match recall_base {
        None if relevant == 0 => {
            return Err(refuse_measure(
                "no relevant document was retrieved, and no recall base was given",
            ))
        }
        None => relevant,
        Some(0) => return Err(refuse_measure("the recall base is 0")),
        Some(r) if r < relevant => {
            return Err(refuse_measure(format!(
                "the recall base {r} is below the {relevant} relevant documents retrieved"
            )))
        }
        Some(r) => r,
    };
    // The real sum at 2^s lies in [floors, floors + inexact], both below 2^126; over R, floored
    // and ceiled, then over 2^s, each end enclosed outward.
    let r128 = u128::from(r);
    let lo = floors / r128;
    let hi = (floors + inexact).div_ceil(r128);
    let (lo, hi) = (
        i128::try_from(lo).map_err(|_| over())?,
        i128::try_from(hi).map_err(|_| over())?,
    );
    let den = 1i128 << s;
    let bounds = Interval::new(enclose_quotient(lo, den)?.0, enclose_quotient(hi, den)?.1)?;
    let exact = exact.and_then(|sum| sum.checked_div(&Rational::integer(i128::from(r))).ok());
    Ok(AveragePrecision {
        exact,
        bounds,
        relevant_retrieved: relevant,
        over: r,
    })
}

/// The cumulated gain of a ranking at every rank (RANK-DCG): `CG[i]` the sum of the first `i`
/// gains, exactly. Järvelin & Kekäläinen's (2000; 2002, §2.1) CG.
///
/// Refused with [`Error::Overflow`] where a sum passes `u64`.
///
/// # Example
///
/// ```
/// use fastwsp::measure::rank::cumulated_gain;
///
/// // Their example G' and CG'.
/// let g = [3, 2, 3, 0, 0, 1, 2, 2, 3, 0];
/// assert_eq!(cumulated_gain(&g)?, [3, 5, 8, 8, 8, 9, 11, 13, 16, 16]);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn cumulated_gain(gains: &[u64]) -> Result<Vec<u64>, Error> {
    // Sized once: a fallible collect would grow the vector by doubling.
    let mut out = Vec::with_capacity(gains.len());
    let mut sum = 0u64;
    for &g in gains {
        sum = sum
            .checked_add(g)
            .ok_or(Error::Overflow { operation: MEASURE })?;
        out.push(sum);
    }
    Ok(out)
}

/// `j` with `base^j = i`, if `i` is a whole power of `base`.
fn whole_log(i: u64, base: u64) -> Option<u64> {
    let (mut p, mut j) = (base, 1);
    while p < i {
        p = p.checked_mul(base)?;
        j += 1;
    }
    (p == i).then_some(j)
}

/// `⌊x · 2^s / d⌋`, and whether it is exact, for `0 < d < 2^64` and `s ≤ 62`, without forming
/// `x · 2^s`: the remainder of `x / d` is below `d`, so its product with `2^s` fits.
fn scaled_floor(x: u128, s: u32, d: u128) -> Option<(u128, bool)> {
    let low = (x % d).checked_mul(1 << s)?;
    let v = (x / d).checked_mul(1 << s)?.checked_add(low / d)?;
    Some((v, low % d == 0))
}

/// The ends of `G / log_b i`, for `i ≥ b ≥ 2`, in fixed point at `2^s`: `G / j` floored and
/// ceiled where `i = b^j`, and otherwise `G · log₂ b / log₂ i` between `G · r_b / (r_i + 2)`
/// floored and `G · (r_b + 2) / r_i` ceiled, the logarithms `r` from [`log2_fixed`] at 48 places.
fn discounted(g: u64, i: u64, base: u64, rb: u128, s: u32) -> Option<(u128, u128)> {
    let ends = |x: u128, lo_d: u128, hi_x: u128, hi_d: u128| {
        let (lo, _) = scaled_floor(x, s, lo_d)?;
        let (hi, exact) = scaled_floor(hi_x, s, hi_d)?;
        Some((lo, hi + u128::from(!exact)))
    };
    let g = u128::from(g);
    if let Some(j) = whole_log(i, base) {
        return ends(g, u128::from(j), g, u128::from(j));
    }
    // log₂ x · 2^48 lies in [r, r + 2), and is r at a power of two.
    let wide = |x: u64| if x.is_power_of_two() { 0 } else { 2 };
    let ri =
        u128::try_from(log2_fixed(&Rational::integer(i128::from(i)), LOG2_FRAC_BITS).ok()?).ok()?;
    // g < 2^64 and rb + 2 < 2^55, so each product fits; ri ≥ 2^48 since i ≥ 2.
    ends(g * rb, ri + wide(i), g * (rb + wide(base)), ri)
}

/// The discounted cumulated gain of a ranking at every rank (RANK-DCG), each in an interval of
/// doubles that holds it: Järvelin & Kekäläinen's (2002, §2.2) DCG with a logarithm of base `b`,
/// `DCG[i] = CG[i]` for `i < b`, and `DCG[i − 1] + G[i] / log_b i` from `i = b` on, so no rank is
/// raised by its discount. Their 2000 paper discounts every rank after the first, which is the
/// same at `b = 2`. A larger base discounts less, for a more patient reader.
///
/// A term at `i = b^j` is `G / j` exactly; any other is `G · log₂ b / log₂ i`, its two logarithms
/// by [`log2_fixed`] at 48 places, so the term lies between `G · r_b / (r_i + 2)` and
/// `G · (r_b + 2) / r_i` (a `+ 2` dropped at a power of two, where the logarithm is exact). The
/// two ends are summed as whole numbers in fixed point at `2^s`, each term's floored and ceiled,
/// and each value is the two sums over `2^s`, enclosed. `s` starts at 62 and falls only as far as
/// the sum needs to stay below `2^126`, the sums rescaled outward when it does, so it falls only
/// once the DCG passes about `2^60` or a gain needs it. A value is widened by its logarithms,
/// about `2^-46` of it, and by at most one unit of `2^-s` for each discounted term, however long
/// the ranking; it is the tightest interval around a whole number until a discounted gain above
/// 0 enters, and the same on every platform.
///
/// Refused with [`Error::OutsideDomain`] when `base` is below 2.
///
/// # Example
///
/// ```
/// use fastwsp::measure::rank::discounted_cumulated_gain;
///
/// // Their example G', base 2: they print DCG' = 3, 5, 6.89, 6.89, 6.89, 7.28, 7.99, 8.66, 9.61, 9.61.
/// let g = [3, 2, 3, 0, 0, 1, 2, 2, 3, 0];
/// let dcg = discounted_cumulated_gain(&g, 2)?;
/// assert_eq!((dcg[0].lo(), dcg[0].hi()), (3.0, 3.0));
/// assert!(dcg[2].lo() > 6.89 && dcg[2].hi() < 6.90); // 5 + 3 / log₂ 3 = 6.8928…
/// assert!((dcg[9].lo() - 9.61).abs() < 0.005);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn discounted_cumulated_gain(gains: &[u64], base: u64) -> Result<Vec<Interval>, Error> {
    let mut d = Discounted::new(base)?;
    let mut out = Vec::with_capacity(gains.len());
    for &g in gains {
        out.push(d.add(g)?);
    }
    Ok(out)
}

/// DCG as a running sum, one gain at a time: its two ends as whole numbers in fixed point at
/// `2^s`. `s` starts at 62 and falls only as far as the sum needs to stay below `2^126`, the ends
/// rescaled outward when it does, so a sum below about `2^60` keeps every bit.
struct Discounted {
    base: u64,
    rb: u128,
    s: u32,
    rank: u64,
    lo: u128,
    hi: u128,
    last: Interval,
}

impl Discounted {
    fn new(base: u64) -> Result<Self, Error> {
        if base < 2 {
            return Err(refuse_measure(format!(
                "the base of the logarithm is {base}; it is at least 2"
            )));
        }
        let rb = u128::try_from(log2_fixed(
            &Rational::integer(i128::from(base)),
            LOG2_FRAC_BITS,
        )?)
        .map_err(|_| Error::Overflow { operation: MEASURE })?;
        Ok(Self {
            base,
            rb,
            s: 62,
            rank: 0,
            lo: 0,
            hi: 0,
            last: Interval::of(&Rational::ZERO),
        })
    }

    /// The DCG once the next rank's gain `g` is added.
    fn add(&mut self, g: u64) -> Result<Interval, Error> {
        let over = || Error::Overflow { operation: MEASURE };
        self.rank += 1;
        if g == 0 {
            return Ok(self.last);
        }
        // A term's high end is below g · 2^s · (1 + 2^-47) + 1 < 2^(bits(g) + s + 1), so with
        // s ≤ 124 − bits(g) and hi < 2^125 their sum stays below 2^126.
        let bits = 64 - g.leading_zeros();
        let mut k = self.s.saturating_sub(124 - bits);
        while self.hi >> k >= 1 << 125 {
            k += 1;
        }
        if k > 0 {
            self.s = self.s.checked_sub(k).ok_or_else(over)?;
            let up = u128::from(self.hi & ((1 << k) - 1) != 0);
            (self.lo, self.hi) = (self.lo >> k, (self.hi >> k) + up);
        }
        let (a, b) = if self.rank < self.base {
            let w = u128::from(g) << self.s;
            (w, w)
        } else {
            discounted(g, self.rank, self.base, self.rb, self.s).ok_or_else(over)?
        };
        self.lo += a;
        self.hi += b;
        let den = 1i128 << self.s;
        let (l, h) = (
            i128::try_from(self.lo).map_err(|_| over())?,
            i128::try_from(self.hi).map_err(|_| over())?,
        );
        self.last = if l == h {
            let (x, y) = enclose_quotient(l, den)?;
            Interval::new(x, y)?
        } else {
            Interval::new(enclose_quotient(l, den)?.0, enclose_quotient(h, den)?.1)?
        };
        Ok(self.last)
    }
}

/// The ideal ranking's gains above 0: the recall base's, highest first (Järvelin & Kekäläinen
/// 2002, eq. 4); zeros follow them. Refused when none is above 0, where every ideal cumulated gain
/// is 0.
fn ideal(recall_base: &[u64]) -> Result<Vec<u64>, Error> {
    let mut best: Vec<u64> = recall_base.iter().copied().filter(|&g| g > 0).collect();
    if best.is_empty() {
        return Err(refuse_measure(
            "the recall base holds no gain above 0, so every ideal gain is 0",
        ));
    }
    best.sort_unstable_by(|a, b| b.cmp(a));
    Ok(best)
}

/// The normalized cumulated gain of a ranking at every rank (RANK-NDCG): `CG[i]` over the ideal's
/// `CG_I[i]`, exactly, component by component (Järvelin & Kekäläinen 2002, §2.3, eq. 5). The
/// ideal is the recall base's gains, every relevant document of the topic with its gain, sorted
/// highest first, then zeros. Where the ranking's relevant documents are documents of the recall
/// base, each once with its gain there, every value is in `[0, 1]`; nothing here can check that,
/// and a gain past the recall base's gives a value above 1.
///
/// Refused as [`cumulated_gain`] is, and with [`Error::OutsideDomain`] when the recall base holds
/// no gain above 0.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::measure::rank::normalized_cumulated_gain;
///
/// // Their G' against their ideal I' = 3, 3, 3, 2, 2, 2, 1, 1, 1, 1: nCG'[2] = 5/6.
/// let g = [3, 2, 3, 0, 0, 1, 2, 2, 3, 0];
/// let n = normalized_cumulated_gain(&g, &[1, 2, 3, 1, 2, 3, 1, 2, 3, 1])?;
/// assert_eq!((n[0], n[1], n[9]), (Rational::ONE, Rational::new(5, 6)?, Rational::new(16, 19)?));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn normalized_cumulated_gain(
    gains: &[u64],
    recall_base: &[u64],
) -> Result<Vec<Rational>, Error> {
    let best = ideal(recall_base)?;
    let over = || Error::Overflow { operation: MEASURE };
    let (mut c, mut ci) = (0u64, 0u64);
    let mut out = Vec::with_capacity(gains.len());
    for (k, &g) in gains.iter().enumerate() {
        c = c.checked_add(g).ok_or_else(over)?;
        ci = ci
            .checked_add(best.get(k).copied().unwrap_or(0))
            .ok_or_else(over)?;
        out.push(Rational::new(i128::from(c), i128::from(ci))?);
    }
    Ok(out)
}

/// The normalized discounted cumulated gain of a ranking at every rank (RANK-NDCG): `DCG[i]`
/// over the ideal's `DCG_I[i]`, component by component (Järvelin & Kekäläinen 2002, §2.3, eq. 5),
/// each as [`discounted_cumulated_gain`] gives it with the same `base`, and the quotient of the
/// two intervals rounded outward, so it holds the real value. The ideal is as for
/// [`normalized_cumulated_gain`]. nDCG at `k` is the `k`-th value.
///
/// Refused as [`discounted_cumulated_gain`] and [`normalized_cumulated_gain`] are.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::{Interval, Rational};
/// use fastwsp::measure::rank::normalized_discounted_cumulated_gain;
///
/// let g = [3, 2, 3, 0, 0, 1, 2, 2, 3, 0];
/// let n = normalized_discounted_cumulated_gain(&g, &[3, 3, 3, 2, 2, 2, 1, 1, 1, 1], 2)?;
/// assert_eq!((n[0].lo(), n[0].hi()), (1.0, 1.0));
/// // (3 + 2) / (3 + 3), both sums exact at base 2: the tightest interval around 5/6.
/// assert_eq!(n[1], Interval::of(&Rational::new(5, 6)?));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn normalized_discounted_cumulated_gain(
    gains: &[u64],
    recall_base: &[u64],
    base: u64,
) -> Result<Vec<Interval>, Error> {
    let best = ideal(recall_base)?;
    let ideal_gain = |k: usize| best.get(k).copied().unwrap_or(0);
    // The ranking's DCG and the ideal's are walked together, one rank at a time.
    let (mut dcg, mut dcg_ideal) = (Discounted::new(base)?, Discounted::new(base)?);
    // a ≥ 0 and b > 0, the ideal's first gain being above 0: [a.lo / b.hi, a.hi / b.lo], each
    // quotient enclosed exactly where its doubles read back, else stepped outward.
    let quotient = |x: f64, y: f64| {
        let q = Rational::from_f64(x)
            .and_then(|x| x.checked_div(&Rational::from_f64(y)?))
            .ok()?;
        Some(q.enclose())
    };
    // The vector is sized once: a fallible collect would grow it by doubling.
    let mut out = Vec::with_capacity(gains.len());
    for (k, &g) in gains.iter().enumerate() {
        let (a, b) = (dcg.add(g)?, dcg_ideal.add(ideal_gain(k))?);
        let lo = a.lo().max(0.0);
        let lo = quotient(lo, b.hi()).map_or_else(|| next_down(lo / b.hi()), |q| q.0);
        let hi = quotient(a.hi(), b.lo()).map_or_else(|| next_up(a.hi() / b.lo()), |q| q.1);
        out.push(Interval::new(lo.max(0.0), hi)?);
    }
    Ok(out)
}

/// [`Collection::bytes`] as a function of the module (RANK-COLLECTION-BYTES), under the name it
/// has in Python, where a collection's bytes are a function of the collection; JavaScript's is
/// its camel case.
///
/// # Example
///
/// ```
/// use fastwsp::measure::rank::{collection_bytes, collection_digest, collection_read, Collection};
///
/// let mut c = Collection::new();
/// c.add(&[0, 1, 1])?;
/// let bytes = collection_bytes(&c);
/// assert_eq!(bytes, c.bytes());
/// assert_eq!(collection_read(&bytes)?, c);
/// assert_eq!(collection_digest(&c), c.digest());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn collection_bytes(collection: &Collection) -> Vec<u8> {
    collection.bytes()
}

/// [`Collection::digest`] as a function of the module (RANK-COLLECTION-BYTES).
pub fn collection_digest(collection: &Collection) -> String {
    collection.digest()
}

/// [`Collection::read`] as a function of the module (RANK-COLLECTION-BYTES), with its refusals.
pub fn collection_read(bytes: &[u8]) -> Result<Collection, Error> {
    Collection::read(bytes)
}

use crate::ground::pick::{decide, verify_decision, Decision, Rule};

const OP_MATCH: &str = "a match";

/// The most documents one match reads (RANK-MATCH): 2¹⁶.
pub const MAX_MATCH_DOCUMENTS: usize = 1 << 16;
/// The most terms the query of one match holds, a repeated one counted again (RANK-MATCH): 2¹⁶.
pub const MAX_MATCH_QUERY: usize = 1 << 16;
/// The most `(term, sum)` pairs the tie group of one match carries (RANK-MATCH): 2¹⁸.
pub const MAX_MATCH_CELLS: usize = 1 << 18;

fn refuse_match(reason: impl Into<String>) -> Error {
    Error::OutsideDomain {
        operation: OP_MATCH,
        reason: reason.into(),
    }
}

/// The scorer of RANK-BM25 for one query, with each term's part floored at 0, and what it counts
/// one document in: how often the document holds each query term, which terms it holds, and the
/// sums they carry. Each list is sized once, at the query's distinct terms.
struct MatchScorer<'c> {
    scorer: Scorer<'c>,
    tfs: Vec<u64>,
    held: Vec<usize>,
    parts: Vec<(usize, i128)>,
}

impl<'c> MatchScorer<'c> {
    /// The parameters are checked as RANK-BM25 checks them, then the query's length.
    fn new(
        collection: &'c Collection,
        query: &[usize],
        k1: Rational,
        b: Rational,
        frac_bits: u32,
    ) -> Result<Self, Error> {
        Scorer::new(collection, &[], k1, b, frac_bits)?;
        if query.len() > MAX_MATCH_QUERY {
            return Err(refuse_match(format!(
                "a query of {} terms; at most {MAX_MATCH_QUERY} are read",
                query.len()
            )));
        }
        let scorer = Scorer::new(collection, query, k1, b, frac_bits)?;
        let terms = scorer.asked.len();
        let (mut tfs, mut held, mut parts) = (Vec::new(), Vec::new(), Vec::new());
        tfs.try_reserve_exact(terms).map_err(|_| overflow())?;
        held.try_reserve_exact(terms).map_err(|_| overflow())?;
        parts.try_reserve_exact(terms).map_err(|_| overflow())?;
        tfs.resize(terms, 0);
        Ok(Self {
            scorer,
            tfs,
            held,
            parts,
        })
    }

    /// The score of one document: the sum over the query's distinct terms of the times the query
    /// asks for the term times its part floored at 0. Each sum above 0 is put in `carried` with
    /// its term, the terms ascending, in a list of exactly that many pairs. After a refusal the
    /// scorer is not used again.
    fn score(
        &mut self,
        document: &[usize],
        carried: Option<&mut Vec<(usize, i128)>>,
    ) -> Result<i128, Error> {
        let c = self.scorer.collection;
        let whole = |x: u64| Rational::integer(i128::from(x));
        let dl = whole(u64::try_from(document.len()).map_err(|_| overflow())?);
        let (k1, b) = (self.scorer.k1, self.scorer.b);
        // k1·B first, as RANK-BM25 takes it, whether or not the document holds a query term.
        let saturation = if k1 == Rational::ZERO {
            Some(Rational::ZERO)
        } else if b == Rational::ZERO {
            Some(k1)
        } else if c.length == 0 {
            None
        } else {
            let relative = dl
                .checked_mul(&whole(c.documents))?
                .checked_div(&whole(c.length))?;
            let norm = Rational::ONE
                .checked_sub(&b)?
                .checked_add(&b.checked_mul(&relative)?)?;
            Some(k1.checked_mul(&norm)?)
        };
        // The query terms the document holds, each counted, then taken in ascending order.
        self.held.clear();
        for t in document {
            if let Ok(k) = self.scorer.asked.binary_search_by_key(t, |a| a.0) {
                if self.tfs[k] == 0 {
                    self.held.push(k);
                }
                self.tfs[k] += 1;
            }
        }
        self.held.sort_unstable();
        self.parts.clear();
        let mut score: i128 = 0;
        for &k in &self.held {
            let tf = whole(std::mem::take(&mut self.tfs[k]));
            let Some(saturation) = saturation else {
                return Err(refuse(
                    "a collection of no terms, while the document holds a query term and k1·b > 0",
                ));
            };
            let (t, times, weight) = &mut self.scorer.asked[k];
            let r = match weight {
                Some(r) => *r,
                None => {
                    let n = i128::from(c.containing(*t));
                    let documents = i128::from(c.documents);
                    let ratio = Rational::new(2 * (documents - n) + 1, 2 * n + 1)?;
                    *weight.insert(log2_fixed(&ratio, self.scorer.frac_bits)?)
                }
            };
            let w = Rational::integer(r)
                .checked_mul(&tf)?
                .checked_div(&saturation.checked_add(&tf)?)?;
            let part = w
                .numerator()
                .div_euclid(w.denominator())
                .max(0)
                .checked_mul(i128::from(*times))
                .ok_or_else(overflow)?;
            score = score.checked_add(part).ok_or_else(overflow)?;
            if part > 0 {
                self.parts.push((*t, part));
            }
        }
        if let Some(list) = carried {
            list.try_reserve_exact(self.parts.len())
                .map_err(|_| overflow())?;
            list.extend_from_slice(&self.parts);
        }
        Ok(score)
    }
}

/// The best match among documents (RANK-MATCH): one tie group, or nothing. It holds the slack of
/// the scores, the decision `ground::pick::decide` made under the caller's rule with its margin
/// widened by that slack, and for each tied document the sum each query term carried. Made by
/// [`best_match`] and checked by [`verify_match`]; [`Match::new`] makes one to be checked.
///
/// Its text is the line `rank-match`, the line `slack`, the nine lines of the decision's text,
/// and one line `carried <index> <term>:<sum> ..` for each tied document, the terms ascending,
/// or `carried <index> none` where its score is 0.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::pick::{Rule, Verdict};
/// use fastwsp::measure::rank::{best_match, Collection};
///
/// let docs: [&[usize]; 3] = [&[0, 1, 1], &[1, 2], &[2, 2, 3]];
/// let mut c = Collection::new();
/// for d in docs {
///     c.add(d)?;
/// }
/// // The best must score above 0; no margin beyond the slack.
/// let rule = Rule::new(Some(Rational::ZERO), None, Rational::ZERO)?;
/// let m = best_match(&c, &[0], &docs, Rational::new(6, 5)?, Rational::new(3, 4)?, 16, &rule)?;
/// assert_eq!((m.slack(), m.decision().verdict(), m.decision().choice()), (3, Verdict::Chosen, Some(0)));
/// assert_eq!((m.carried(), m.scores()), (&[vec![(0, 20885)]][..], vec![20885]));
/// assert!(m.text().ends_with("tied 0\ngap 20885\ncarried 0 0:20885\n"));
/// assert_eq!(m.bytes(), m.text().into_bytes());
/// assert!(m.digest().starts_with("99fc4ed9"));
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Match {
    slack: u64,
    decision: Decision,
    carried: Vec<Vec<(usize, i128)>>,
}

impl Match {
    /// A match with these parts, as a certificate to be checked. Refused with `OutsideDomain`
    /// for a decision over more than [`MAX_MATCH_DOCUMENTS`] options; a `carried` that has not
    /// one list for each tied option; a list of more than [`MAX_MATCH_QUERY`] pairs; more than
    /// [`MAX_MATCH_CELLS`] pairs in all; a list whose terms do not rise strictly; and a sum that
    /// is not above 0. Refused with `Overflow` for a list whose sum leaves `i128`.
    pub fn new(
        slack: u64,
        decision: Decision,
        carried: Vec<Vec<(usize, i128)>>,
    ) -> Result<Self, Error> {
        if decision.options() > MAX_MATCH_DOCUMENTS {
            return Err(refuse_match(format!(
                "a decision over {} options; at most {MAX_MATCH_DOCUMENTS} documents are read",
                decision.options()
            )));
        }
        if carried.len() != decision.tied().len() {
            return Err(refuse_match(format!(
                "{} lists of carried sums for {} tied documents",
                carried.len(),
                decision.tied().len()
            )));
        }
        let mut cells = 0usize;
        for list in &carried {
            if list.len() > MAX_MATCH_QUERY {
                return Err(refuse_match(format!(
                    "a list of {} carried sums; at most {MAX_MATCH_QUERY}",
                    list.len()
                )));
            }
            cells += list.len();
            if cells > MAX_MATCH_CELLS {
                return Err(refuse_match(format!(
                    "more than {MAX_MATCH_CELLS} carried sums in all"
                )));
            }
            if list.windows(2).any(|w| w[0].0 >= w[1].0) {
                return Err(refuse_match("carried terms that do not rise strictly"));
            }
            if let Some((t, s)) = list.iter().find(|(_, s)| *s <= 0) {
                return Err(refuse_match(format!(
                    "the term {t} carries {s}; a carried sum is above 0"
                )));
            }
        }
        for list in &carried {
            list.iter()
                .try_fold(0i128, |sum, (_, s)| sum.checked_add(*s))
                .ok_or(Error::Overflow {
                    operation: OP_MATCH,
                })?;
        }
        Ok(Self {
            slack,
            decision,
            carried,
        })
    }

    /// How far below the real score a computed one may lie: what [`match_slack`] gave.
    pub fn slack(&self) -> u64 {
        self.slack
    }

    /// The decision over the documents' scores, under the caller's rule with its margin widened
    /// by the slack: its tied options are the tie group, as indices of the documents.
    pub fn decision(&self) -> &Decision {
        &self.decision
    }

    /// For each tied document, in the order of the decision's tied options, the sum each query
    /// term carried: `(term, sum)`, the terms ascending, only sums above 0.
    pub fn carried(&self) -> &[Vec<(usize, i128)>] {
        &self.carried
    }

    /// The tied documents' scores, in the same order: the sum of each list.
    pub fn scores(&self) -> Vec<i128> {
        let sum = |list: &Vec<(usize, i128)>| list.iter().map(|(_, s)| *s).sum();
        self.carried.iter().map(sum).collect()
    }

    /// Its text: `rank-match`, `slack`, the decision's nine lines, and one `carried` line for
    /// each tied document.
    pub fn text(&self) -> String {
        let mut text = format!("rank-match\nslack {}\n{}", self.slack, self.decision.text());
        for (i, list) in self.decision.tied().iter().zip(&self.carried) {
            let pairs: Vec<String> = list.iter().map(|(t, s)| format!("{t}:{s}")).collect();
            let line = if pairs.is_empty() {
                "none".to_string()
            } else {
                pairs.join(" ")
            };
            text.push_str(&format!("carried {i} {line}\n"));
        }
        text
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

/// The sums each query term carries for one document (RANK-MATCH): `(term, sum)`, the terms
/// ascending, only sums above 0. A term's sum is the times the query asks for it times what
/// [`Collection::bm25`] adds for one occurrence of it in the query, floored at 0: a term found in
/// half the collection or more adds nothing and never takes away. The document's score for the
/// match is the sum of the list, 0 when it is empty: never below 0, and never below the score
/// [`Collection::bm25`] gives.
///
/// Refused as [`Collection::bm25`] refuses, in its words, and with `OutsideDomain` for a query
/// of more than [`MAX_MATCH_QUERY`] terms.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::measure::rank::{match_terms, Collection};
///
/// let docs: [&[usize]; 3] = [&[0, 1, 1], &[1, 2], &[2, 2, 3]];
/// let mut c = Collection::new();
/// for d in docs {
///     c.add(d)?;
/// }
/// let (k1, b) = (Rational::new(6, 5)?, Rational::new(3, 4)?);
/// // Term 1 is in two of the three documents: BM25 takes 29,162 away for it, the match nothing.
/// assert_eq!(c.bm25(&[3, 1, 0], docs[0], k1, b, 16)?, -8277);
/// assert_eq!(match_terms(&c, &[3, 1, 0], docs[0], k1, b, 16)?, vec![(0, 20885)]);
/// assert_eq!(match_terms(&c, &[1], docs[0], k1, b, 16)?, vec![]);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn match_terms(
    collection: &Collection,
    query: &[usize],
    document: &[usize],
    k1: Rational,
    b: Rational,
    frac_bits: u32,
) -> Result<Vec<(usize, i128)>, Error> {
    let mut scorer = MatchScorer::new(collection, query, k1, b, frac_bits)?;
    let mut carried = Vec::new();
    scorer.score(document, Some(&mut carried))?;
    Ok(carried)
}

/// How far below the real score a computed one may lie (RANK-MATCH): 3 for every place of the
/// query whose term can add, which is a term found in fewer than half the collection's
/// documents. It is 0 for an empty query and for an empty collection.
///
/// Refused with `OutsideDomain` for a query of more than [`MAX_MATCH_QUERY`] terms.
///
/// # Example
///
/// ```
/// use fastwsp::measure::rank::{match_slack, Collection};
///
/// let mut c = Collection::new();
/// for d in [&[0, 1, 1][..], &[1, 2], &[2, 2, 3]] {
///     c.add(d)?;
/// }
/// // Terms 0 and 3 are each in one document of three; term 1 is in two, and cannot add.
/// assert_eq!(match_slack(&c, &[3, 1, 0])?, 6);
/// assert_eq!(match_slack(&c, &[0, 0, 3])?, 9);
/// assert_eq!((match_slack(&c, &[1])?, match_slack(&c, &[])?), (0, 0));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn match_slack(collection: &Collection, query: &[usize]) -> Result<u64, Error> {
    if query.len() > MAX_MATCH_QUERY {
        return Err(refuse_match(format!(
            "a query of {} terms; at most {MAX_MATCH_QUERY} are read",
            query.len()
        )));
    }
    let documents = u128::from(collection.documents);
    let live = |t: &&usize| 2 * u128::from(collection.containing(**t)) < documents;
    Ok(query.iter().filter(live).map(|_| 3u64).sum())
}

/// The best match among `documents` for `query` (RANK-MATCH): one tie group, or nothing.
///
/// Every document is scored as [`match_terms`] scores it. The decision is
/// [`crate::ground::pick::decide`]'s over those scores, under `rule` with its margin widened by
/// [`match_slack`]: where the best score does not pass the rule's floor, or there is no document,
/// nothing is tied; otherwise the tie group is every document the best leads by no more than
/// the widened margin. It never picks among the tied.
///
/// **What is proved.** With `R` a document's real score at `2^frac_bits` (each term's weight
/// `max(log₂((N − n + ½)/(n + ½)), 0)`, exact), a computed score lies in `(R − slack, R]`, and
/// equals `R` where the slack is 0. So every document outside the tie group has a real score
/// below the real score of each document of the best computed score by more than `rule`'s own
/// margin; where the floor passes, the document of the largest real score is in the group, and
/// the real best passes the floor too. A floor that fails says only that the computed score did
/// not pass.
///
/// The documents are read twice and never copied: beyond them it holds 32 bytes a document
/// while it decides, 96 a distinct query term, 32 a tied document and 32 a carried pair.
///
/// Refused as [`match_terms`] refuses, the parameters checked even where there are no
/// documents; with `OutsideDomain` for more than [`MAX_MATCH_DOCUMENTS`] documents and for a
/// tie group that carries more than [`MAX_MATCH_CELLS`] pairs; and with `Overflow` where the
/// widened margin does not fit, or where [`crate::ground::pick::decide`] refuses.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::pick::{Rule, Verdict};
/// use fastwsp::measure::rank::{best_match, verify_match, Collection};
///
/// let docs: [&[usize]; 3] = [&[0, 1, 1], &[1, 2], &[2, 2, 3]];
/// let mut c = Collection::new();
/// for d in docs {
///     c.add(d)?;
/// }
/// let (k1, b) = (Rational::new(6, 5)?, Rational::new(3, 4)?);
/// // At least 1, to count as a match at all.
/// let rule = Rule::new(None, Some(Rational::ONE), Rational::ZERO)?;
/// // By BM25 document 2 alone leads; with the floor, documents 0 and 2 tie, one term each.
/// let m = best_match(&c, &[3, 1, 0], &docs, k1, b, 16, &rule)?;
/// assert_eq!((m.decision().verdict(), m.decision().tied()), (Verdict::Tied, &[0, 2][..]));
/// assert_eq!(m.carried(), &[vec![(0, 20885)], vec![(3, 20885)]]);
/// assert!(verify_match(&c, &[3, 1, 0], &docs, k1, b, 16, &rule, &m)?.is_empty());
/// // A term in two documents of three adds nothing: no document matches.
/// let m = best_match(&c, &[1], &docs, k1, b, 16, &rule)?;
/// assert_eq!((m.decision().verdict(), m.slack()), (Verdict::Nothing, 0));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn best_match<D: AsRef<[usize]>>(
    collection: &Collection,
    query: &[usize],
    documents: &[D],
    k1: Rational,
    b: Rational,
    frac_bits: u32,
    rule: &Rule,
) -> Result<Match, Error> {
    let mut scorer = MatchScorer::new(collection, query, k1, b, frac_bits)?;
    if documents.len() > MAX_MATCH_DOCUMENTS {
        return Err(refuse_match(format!(
            "{} documents; at most {MAX_MATCH_DOCUMENTS} are read",
            documents.len()
        )));
    }
    let slack = match_slack(collection, query)?;
    let margin = rule
        .margin()
        .checked_add(&Rational::integer(i128::from(slack)))?;
    let widened = Rule::new(rule.above().copied(), rule.at_least().copied(), margin)?;
    let mut scores: Vec<Rational> = Vec::new();
    scores
        .try_reserve_exact(documents.len())
        .map_err(|_| overflow())?;
    for document in documents {
        scores.push(Rational::integer(scorer.score(document.as_ref(), None)?));
    }
    let decision = decide(&scores, &widened)?;
    drop(scores);
    let mut carried: Vec<Vec<(usize, i128)>> = Vec::new();
    carried
        .try_reserve_exact(decision.tied().len())
        .map_err(|_| overflow())?;
    let mut cells = 0usize;
    for &i in decision.tied() {
        let mut list = Vec::new();
        scorer.score(documents[i].as_ref(), Some(&mut list))?;
        cells += list.len();
        if cells > MAX_MATCH_CELLS {
            return Err(refuse_match(format!(
                "the tie group carries more than {MAX_MATCH_CELLS} (term, sum) pairs"
            )));
        }
        carried.push(list);
    }
    Match::new(slack, decision, carried)
}

/// The reasons `found` is not the match of these inputs (RANK-MATCH); empty when it is.
///
/// It reads the collection's three counts and does its own arithmetic: it calls neither
/// [`best_match`] nor [`match_terms`], [`match_slack`] or [`Collection::bm25`]. In this order:
/// the decision is over as many options as there are documents, and every carried term is a
/// term of the query that its document holds; the slack is 3 for every place of the query whose
/// term can add; the decision's rule is `rule` with its margin widened by that slack; every
/// document's score is computed again, and each tied document's pairs equal the ones carried;
/// and the decision is checked against those scores by
/// [`crate::ground::pick::verify_decision`], whose reasons are added.
///
/// Refused as [`best_match`] refuses its parameters, its sizes and a document; and where
/// [`crate::ground::pick::verify_decision`] refuses.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::pick::Rule;
/// use fastwsp::measure::rank::{best_match, verify_match, Collection, Match};
///
/// let docs: [&[usize]; 3] = [&[0, 1, 1], &[1, 2], &[2, 2, 3]];
/// let mut c = Collection::new();
/// for d in docs {
///     c.add(d)?;
/// }
/// let (k1, b) = (Rational::new(6, 5)?, Rational::new(3, 4)?);
/// let rule = Rule::new(Some(Rational::ZERO), None, Rational::ZERO)?;
/// let m = best_match(&c, &[0], &docs, k1, b, 16, &rule)?;
/// assert!(verify_match(&c, &[0], &docs, k1, b, 16, &rule, &m)?.is_empty());
/// // A match that carries one unit more is found.
/// let forged = Match::new(m.slack(), m.decision().clone(), vec![vec![(0, 20886)]])?;
/// assert!(!verify_match(&c, &[0], &docs, k1, b, 16, &rule, &forged)?.is_empty());
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[allow(clippy::too_many_arguments)]
pub fn verify_match<D: AsRef<[usize]>>(
    collection: &Collection,
    query: &[usize],
    documents: &[D],
    k1: Rational,
    b: Rational,
    frac_bits: u32,
    rule: &Rule,
    found: &Match,
) -> Result<Vec<String>, Error> {
    let outside = |reason: String| Error::OutsideDomain {
        operation: OP,
        reason,
    };
    let over = || Error::Overflow { operation: OP };
    let (count, length) = (collection.documents(), collection.length());
    if count == 0 {
        return Err(outside("a collection of no documents".into()));
    }
    if k1 < Rational::ZERO {
        return Err(outside(format!("k1 = {k1}; it is at least 0")));
    }
    if b < Rational::ZERO || b > Rational::ONE {
        return Err(outside(format!("b = {b}; it lies in [0, 1]")));
    }
    if frac_bits > LOG2_FRAC_BITS {
        return Err(outside(format!(
            "{frac_bits} binary places; at most {LOG2_FRAC_BITS}"
        )));
    }
    if query.len() > MAX_MATCH_QUERY || documents.len() > MAX_MATCH_DOCUMENTS {
        return Err(refuse_match(format!(
            "a query of {} terms and {} documents; at most {MAX_MATCH_QUERY} and {MAX_MATCH_DOCUMENTS} are read",
            query.len(),
            documents.len()
        )));
    }
    // The query's distinct terms, ascending: the term, the places that ask for it, its weight
    // once taken, and its occurrences in the document being read.
    let mut sorted = query.to_vec();
    sorted.sort_unstable();
    let mut asked: Vec<(usize, u64, Option<i128>, u64)> = Vec::new();
    for t in sorted {
        match asked.last_mut() {
            Some(last) if last.0 == t => last.1 += 1,
            _ => asked.push((t, 1, None, 0)),
        }
    }
    let live = |a: &&(usize, u64, Option<i128>, u64)| {
        2 * u128::from(collection.containing(a.0)) < u128::from(count)
    };
    let slack = 3 * asked.iter().filter(live).map(|a| a.1).sum::<u64>();
    let widening = Rational::integer(i128::from(slack));
    let margin = rule.margin().checked_add(&widening)?;
    let (decision, mut reasons) = (found.decision(), Vec::new());
    if decision.options() != documents.len() {
        reasons.push(format!(
            "its decision counts {} options, and there are {} documents",
            decision.options(),
            documents.len()
        ));
        return Ok(reasons);
    }
    for (i, list) in decision.tied().iter().zip(found.carried()) {
        let document = documents[*i].as_ref();
        for (t, _) in list {
            if asked.binary_search_by_key(t, |a| a.0).is_err() || !document.contains(t) {
                reasons.push(format!(
                    "document {i} carries a sum for the term {t}, which it and the query do not share"
                ));
            }
        }
    }
    if found.slack() != slack {
        reasons.push(format!("its slack is {}; it is {slack}", found.slack()));
    }
    let held = decision.rule();
    if (held.above(), held.at_least(), held.margin()) != (rule.above(), rule.at_least(), &margin) {
        reasons.push(format!(
            "its decision's rule is not the rule given with the margin {margin}"
        ));
    }
    let whole = |x: u64| Rational::integer(i128::from(x));
    let mut scores: Vec<Rational> = Vec::new();
    scores
        .try_reserve_exact(documents.len())
        .map_err(|_| over())?;
    let mut tied = decision.tied().iter().zip(found.carried()).peekable();
    for (i, document) in documents.iter().enumerate() {
        let document = document.as_ref();
        let carried = tied.next_if(|(j, _)| **j == i).map(|(_, list)| list);
        let dl = whole(u64::try_from(document.len()).map_err(|_| over())?);
        let saturation = if k1 == Rational::ZERO {
            Some(Rational::ZERO)
        } else if b == Rational::ZERO {
            Some(k1)
        } else if length == 0 {
            None
        } else {
            let relative = dl.checked_mul(&whole(count))?.checked_div(&whole(length))?;
            let norm = Rational::ONE
                .checked_sub(&b)?
                .checked_add(&b.checked_mul(&relative)?)?;
            Some(k1.checked_mul(&norm)?)
        };
        for t in document {
            if let Ok(k) = asked.binary_search_by_key(t, |a| a.0) {
                asked[k].3 += 1;
            }
        }
        let (mut score, mut pairs): (i128, Vec<(usize, i128)>) = (0, Vec::new());
        for (t, times, weight, tf) in &mut asked {
            let tf = whole(std::mem::take(tf));
            if tf == Rational::ZERO {
                continue;
            }
            let Some(saturation) = saturation else {
                return Err(outside(
                    "a collection of no terms, while the document holds a query term and k1·b > 0"
                        .into(),
                ));
            };
            let r = match weight {
                Some(r) => *r,
                None => {
                    let n = i128::from(collection.containing(*t));
                    let ratio = Rational::new(2 * (i128::from(count) - n) + 1, 2 * n + 1)?;
                    *weight.insert(log2_fixed(&ratio, frac_bits)?)
                }
            };
            let w = Rational::integer(r)
                .checked_mul(&tf)?
                .checked_div(&saturation.checked_add(&tf)?)?;
            let floored = w.numerator().div_euclid(w.denominator()).max(0);
            let part = floored.checked_mul(i128::from(*times)).ok_or_else(over)?;
            score = score.checked_add(part).ok_or_else(over)?;
            if part > 0 && carried.is_some() {
                pairs.push((*t, part));
            }
        }
        if let Some(list) = carried.filter(|list| **list != pairs) {
            reasons.push(format!(
                "document {i} is carried by {list:?}; its terms carry {pairs:?}"
            ));
        }
        scores.push(Rational::integer(score));
    }
    reasons.extend(verify_decision(&scores, decision)?);
    Ok(reasons)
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

    #[test]
    fn rank_orders_bm25s_scores_highest_first_a_tie_to_the_lower_index() {
        let mut rng = Seed(9).stream("rank");
        let mut draw = |n: u64| rng.below(n).unwrap();
        let mut ties = 0;
        for _ in 0..80 {
            let terms = 1 + draw(12);
            let docs: Vec<Vec<usize>> = (0..1 + draw(25))
                .map(|_| (0..draw(15)).map(|_| draw(terms) as usize).collect())
                .collect();
            let collection = of(&docs.iter().map(Vec::as_slice).collect::<Vec<_>>());
            if collection.length() == 0 {
                continue;
            }
            let query: Vec<usize> = (0..draw(5)).map(|_| draw(terms + 2) as usize).collect();
            let (k1, b, f) = (
                q(draw(9) as i128, 4),
                q(draw(5) as i128, 4),
                draw(20) as u32,
            );
            let mut want: Vec<(usize, i128)> = docs
                .iter()
                .enumerate()
                .map(|(i, d)| (i, collection.bm25(&query, d, k1, b, f).unwrap()))
                .collect();
            want.sort_by_key(|&(i, s)| (std::cmp::Reverse(s), i));
            ties += want.windows(2).filter(|w| w[0].1 == w[1].1).count();
            for top in 0..=docs.len() + 1 {
                let got = collection.rank(&query, &docs, k1, b, f, top).unwrap();
                assert_eq!(got, want[..top.min(docs.len())], "top {top}");
                // An iterator that makes each document as it is asked for, and tells no length,
                // ranks the same.
                let made = (0..docs.len()).map(|i| docs[i].clone()).filter(|_| true);
                let lazy = collection.rank(&query, made, k1, b, f, top).unwrap();
                assert_eq!(lazy, got, "top {top}, made as asked");
            }
            // Documents outside the collection are ranked as bm25 scores them, as slices too.
            let slices: Vec<&[usize]> = docs.iter().rev().map(Vec::as_slice).collect();
            let reversed = collection
                .rank(&query, &slices, k1, b, f, usize::MAX)
                .unwrap();
            assert_eq!(reversed.len(), docs.len());
            for (i, score) in reversed {
                assert_eq!(score, collection.bm25(&query, slices[i], k1, b, f).unwrap());
            }
        }
        assert!(ties > 20, "{ties} ties seen");
    }

    #[test]
    fn rank_refuses_as_bm25_even_with_no_documents() {
        let none: [&[usize]; 0] = [];
        let outside =
            |r: Result<Vec<(usize, i128)>, Error>| matches!(r, Err(Error::OutsideDomain { .. }));
        let (k1, b) = (q(6, 5), q(3, 4));
        assert!(outside(Collection::new().rank(&[0], &none, k1, b, 8, 5)));
        let c = of(&[&[0, 1], &[1]]);
        assert!(outside(c.rank(&[0], &none, q(-1, 1), b, 8, 5)));
        assert!(outside(c.rank(&[0], &none, k1, q(5, 4), 8, 5)));
        assert!(outside(c.rank(&[0], &none, k1, b, LOG2_FRAC_BITS + 1, 5)));
        assert_eq!(c.rank(&[0], &none, k1, b, 8, 5).unwrap(), []);
        // A collection of no terms: a document holding a query term cannot be scored with
        // k1·b > 0, and that refusal is the ranking's; without one, it scores 0.
        let empty = of(&[&[]]);
        assert!(outside(empty.rank(&[0], &[vec![1], vec![0]], k1, b, 8, 5)));
        assert!(outside(empty.rank(&[0], &[vec![1], vec![0]], k1, b, 8, 0)));
        assert_eq!(
            empty.rank(&[0], &[vec![1], vec![2]], k1, b, 8, 5).unwrap(),
            [(0, 0), (1, 0)]
        );
    }

    // PageRank, against the exact solution of π·(I − dP) = (1 − d)·v in rationals.
    fn solve(rows: &Rows, v: &[(usize, Rational)], d: &Rational) -> Vec<Rational> {
        let n = rows.nodes();
        // A = (I − dP)ᵀ, b = (1 − d)·v: A·πᵀ = b.
        let mut a = vec![vec![Rational::ZERO; n + 1]; n];
        for (i, row) in a.iter_mut().enumerate() {
            row[i] = Rational::ONE;
        }
        let edges = (0..n).flat_map(|u| rows.row(u).0.iter().map(move |&t| (u, t as usize)));
        for (u, t) in edges {
            let p = d.checked_mul(&rows.share(u, t).unwrap()).unwrap();
            a[t][u] = a[t][u].checked_sub(&p).unwrap();
        }
        let one_minus = Rational::ONE.checked_sub(d).unwrap();
        for (u, w) in v {
            let cell = &mut a[*u][n];
            *cell = cell
                .checked_add(&one_minus.checked_mul(w).unwrap())
                .unwrap();
        }
        for c in 0..n {
            let p = (c..n).find(|&r| a[r][c] != Rational::ZERO).unwrap();
            a.swap(c, p);
            let pivot = a[c][c];
            let lead: Vec<Rational> = a[c]
                .iter()
                .map(|x| x.checked_div(&pivot).unwrap())
                .collect();
            for (r, row) in a.iter_mut().enumerate() {
                let f = row[c];
                if r == c {
                    row.clone_from(&lead);
                } else if f != Rational::ZERO {
                    for (cell, l) in row.iter_mut().zip(&lead) {
                        *cell = cell.checked_sub(&f.checked_mul(l).unwrap()).unwrap();
                    }
                }
            }
        }
        a.into_iter().map(|row| row[n]).collect()
    }

    fn encloses(pr: &PageRank, exact: &[Rational]) {
        for (u, pi) in exact.iter().enumerate() {
            let (lo, hi) = pi.enclose();
            let x = pr.estimate(u);
            assert!(
                next_down(x - pr.radius()) <= lo && hi <= next_up(x + pr.radius()),
                "{u}"
            );
        }
    }

    fn graphs() -> Vec<Rows> {
        vec![
            // A cycle with a self-edge, uneven weights and a row of no weight (4).
            Rows::from_counts(
                5,
                &[
                    (0, 1, 3),
                    (0, 2, 1),
                    (1, 0, 1),
                    (1, 3, 2),
                    (2, 2, 1),
                    (2, 4, 5),
                    (3, 1, 7),
                ],
            )
            .unwrap(),
            // Weights past 2^53, so a double's share is not one rounding of the exact share.
            Rows::from_counts(
                3,
                &[
                    (0, 1, u64::MAX),
                    (0, 2, u64::MAX / 3 * 2),
                    (1, 0, 1 << 60),
                    (2, 0, u64::MAX / 5),
                    (2, 1, u64::MAX / 5 * 4),
                ],
            )
            .unwrap(),
        ]
    }

    #[test]
    fn pagerank_encloses_the_exact_solution_and_proves_its_order() {
        let r = |n, d| Rational::new(n, d).unwrap();
        for rows in graphs() {
            let n = rows.nodes();
            for d in [r(17, 20), r(1, 2), r(99, 100), r(1, 7)] {
                for v in [
                    vec![(0, Rational::ONE)],
                    vec![(1, r(1, 3)), (n - 1, r(2, 3))],
                ] {
                    let exact = solve(&rows, &v, &d);
                    for k in [0, 1, 2, n] {
                        for max_steps in [0, 1, 5, 1000] {
                            let pr = pagerank(&rows, &v, &d, k, max_steps).unwrap();
                            encloses(&pr, &exact);
                            assert!(pr.steps() <= max_steps);
                            // Every node of a group is above every node of the groups after it.
                            let flat: Vec<usize> = pr.groups().iter().flatten().copied().collect();
                            for (i, g) in pr.groups().iter().enumerate() {
                                for later in &pr.groups()[i + 1..] {
                                    for a in g {
                                        for b in later {
                                            assert!(exact[*a] > exact[*b]);
                                        }
                                    }
                                }
                            }
                            // And the groups hold the top k: nothing left out is above them.
                            for u in (0..n).filter(|u| !flat.contains(u)) {
                                if let Some(g) = pr.groups().last() {
                                    assert!(g.iter().all(|a| exact[*a] >= exact[u]));
                                }
                            }
                            assert!(flat.len() >= k.min(n));
                            // The rule: neighbours across groups differ by more than twice the
                            // radius, neighbours inside a group by no more.
                            let x = |u: usize| pr.estimate(u);
                            let gap = 2.0 * pr.radius();
                            for w in pr.groups().windows(2) {
                                let (a, b) = (*w[0].last().unwrap(), w[1][0]);
                                assert!(next_down(x(a) - x(b)) > gap);
                            }
                            for g in pr.groups() {
                                for w in g.windows(2) {
                                    assert!(next_down(x(w[0]) - x(w[1])) <= gap);
                                }
                            }
                        }
                    }
                    let pr = pagerank(&rows, &v, &d, n, 1000).unwrap();
                    assert!(pr.decided(), "{d}");
                }
            }
        }
    }

    #[test]
    fn pagerank_ties_unreached_nodes_and_refusals() {
        let r = |n, d| Rational::new(n, d).unwrap();
        // Twins 1 and 2; 3 and 4 unreached from 0, so exactly 0 both.
        let rows =
            Rows::from_counts(5, &[(0, 1, 1), (0, 2, 1), (1, 0, 1), (2, 0, 1), (3, 4, 1)]).unwrap();
        let one = [(0, Rational::ONE)];
        let pr = pagerank(&rows, &one, &r(17, 20), 2, 10_000).unwrap();
        assert_eq!(pr.groups(), &[vec![0], vec![1, 2]]);
        assert!(pr.steps() < 10_000); // it stopped where the doubles stopped falling
        let pr = pagerank(&rows, &one, &r(17, 20), 4, 10_000).unwrap();
        assert_eq!(pr.groups(), &[vec![0], vec![1, 2], vec![3, 4]]);
        assert_eq!((pr.estimate(3), pr.estimate(9)), (0.0, 0.0));
        // A row of no weight: the mass that reaches it leaves.
        let leak = Rows::from_counts(2, &[(0, 1, 1)]).unwrap();
        let pr = pagerank(&leak, &one, &r(1, 2), 2, 1000).unwrap();
        assert!(pr.estimates().iter().sum::<f64>() < 0.76);
        for d in [Rational::ZERO, Rational::ONE, r(3, 2), r(-1, 2)] {
            assert!(matches!(
                pagerank(&rows, &one, &d, 1, 10),
                Err(Error::OutsideDomain { .. })
            ));
        }
        for v in [
            vec![(5, Rational::ONE)],
            vec![(0, r(1, 2))],
            vec![(0, r(3, 2)), (1, r(-1, 2))],
        ] {
            let got = pagerank(&rows, &v, &r(1, 2), 1, 10);
            assert!(matches!(got, Err(Error::OutsideDomain { .. })), "{v:?}");
        }
        // Every node asked for: the groups hold them all, and nothing wraps.
        let all = pagerank(&rows, &one, &r(17, 20), usize::MAX, 10_000).unwrap();
        assert_eq!(all.groups().iter().map(Vec::len).sum::<usize>(), 5);
        assert_eq!(
            all.groups(),
            pagerank(&rows, &one, &r(17, 20), 5, 10_000)
                .unwrap()
                .groups()
        );
    }

    #[test]
    fn pagerank_radius_is_the_residual_over_one_minus_d() {
        // 0 → 1, 1 a row of no weight, d = 1/2, no step: x = (1, 0), r = (−1/2, 1/2), ‖r‖₁ = 1, so the
        // radius is 1 / (1/2) = 2, up to the rounding of the bound itself.
        let rows = Rows::from_counts(2, &[(0, 1, 1)]).unwrap();
        let half = Rational::new(1, 2).unwrap();
        let pr = pagerank(&rows, &[(0, Rational::ONE)], &half, 1, 0).unwrap();
        assert!(
            pr.radius() >= 2.0 && pr.radius() < 2.0 + 1e-14,
            "{}",
            pr.radius()
        );
        assert_eq!(pr.steps(), 0);
        assert_eq!(pr.groups(), &[vec![0, 1]]); // 1 − 0 is within 2·2
    }

    #[test]
    fn share_ends_hold_the_exact_share() {
        let big = [u64::MAX, u64::MAX - 1, (1 << 53) + 1, (1 << 60) + 7, 3, 1];
        let small = [1u64, 2, 3, 7, 10, (1 << 53) - 1];
        for set in [&big[..], &small[..]] {
            for &w in set {
                for &other in set {
                    let total = u128::from(w) + u128::from(other);
                    let share = w as f64 / total as f64;
                    let (lo, hi) = share_ends(w, total, share);
                    let exact = Rational::new(i128::from(w), total as i128).unwrap();
                    let (elo, ehi) = exact.enclose();
                    assert!(lo <= elo && ehi <= hi, "{w} / {total}");
                    assert!(hi - lo <= 8.0 * f64::EPSILON * share, "{w} / {total}");
                }
            }
        }
        assert_eq!(share_ends(5, 5, 1.0), (1.0, 1.0));
    }

    #[test]
    fn the_highest_by_one_pass_and_by_selection_agree_with_a_sort() {
        // Values with many ties, as an iteration's exact zeros and twins give.
        let mut state = 7u64;
        let x: Vec<f64> = (0..300)
            .map(|_| {
                state = state
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                ((state >> 59) as f64) / 8.0
            })
            .collect();
        let mut sorted: Vec<usize> = (0..x.len()).collect();
        sorted.sort_by(|&a, &b| x[b].total_cmp(&x[a]).then(a.cmp(&b)));
        let mut order = Vec::new();
        for k in [1, 5, SCAN - 1, SCAN, 100, 299, 400] {
            let separated = top_separated(&x, k, 0.0, &mut order);
            let m = (k + 1).min(x.len());
            assert_eq!(order, sorted[..m], "{k}");
            assert_eq!(
                separated,
                order.windows(2).all(|w| x[w[0]] > x[w[1]]),
                "{k}"
            );
        }
        assert!(top_separated(&x, 0, 1e9, &mut order));
    }
}

#[cfg(test)]
mod ranking_measure_tests {
    use super::*;
    use crate::ground::seed::Seed;

    fn q(n: i128, d: i128) -> Rational {
        Rational::new(n, d).unwrap()
    }

    /// Järvelin & Kekäläinen's example: a ranking's gains G', and the ideal I' of its topic.
    const G: [u64; 10] = [3, 2, 3, 0, 0, 1, 2, 2, 3, 0];
    const IDEAL: [u64; 10] = [3, 3, 3, 2, 2, 2, 1, 1, 1, 1];

    fn outside<T: std::fmt::Debug>(r: Result<T, Error>) -> bool {
        matches!(r, Err(Error::OutsideDomain { .. }))
    }

    /// An interval's two ends, rounded to two places, are both `printed`.
    fn prints(i: Interval, printed: f64) -> bool {
        let two = |x: f64| (x * 100.0).round();
        two(i.lo()) == two(printed) && two(i.hi()) == two(printed)
    }

    #[test]
    fn precision_at_k_is_the_relevant_among_the_first_k_over_k() {
        assert_eq!(precision_at_k(&G, 1).unwrap(), Rational::ONE);
        assert_eq!(precision_at_k(&G, 5).unwrap(), q(3, 5));
        assert_eq!(precision_at_k(&G, 10).unwrap(), q(7, 10));
        // Past the ranking, the missing places are not relevant.
        assert_eq!(precision_at_k(&G, 20).unwrap(), q(7, 20));
        assert_eq!(precision_at_k(&[], 3).unwrap(), Rational::ZERO);
        let top = usize::MAX;
        assert_eq!(
            precision_at_k(&[u64::MAX, 0, 1], top).unwrap(),
            q(2, top as i128)
        );
        assert!(outside(precision_at_k(&G, 0)));
    }

    #[test]
    fn average_precision_is_the_appendix_example_over_either_denominator() {
        // Relevant at ranks 1, 2, 4 and 7: (1 + 1 + 3/4 + 4/7) = 93/28.
        let g = [1, 1, 0, 1, 0, 0, 1];
        let ap = average_precision(&g, Some(4)).unwrap();
        assert_eq!(
            (ap.exact(), ap.relevant_retrieved(), ap.over()),
            (Some(q(93, 112)), 4, 4)
        );
        assert!(ap.bounds().contains(&q(93, 112)));
        // Harman's form, over the relevant retrieved, is the same here; a fifth never retrieved
        // counts 0.
        assert_eq!(average_precision(&g, None).unwrap(), ap);
        let five = average_precision(&g, Some(5)).unwrap();
        assert_eq!((five.exact(), five.over()), (Some(q(93, 140)), 5));
        // Gains are levels: any gain above 0 is relevant.
        assert_eq!(
            average_precision(&[7, u64::MAX, 0, 2, 0, 0, 1], Some(4)).unwrap(),
            ap
        );
        // Every precision exact at 2^s: the bounds are the tightest interval around 11/12.
        let exact = average_precision(&[1, 1, 0, 1], None).unwrap();
        assert_eq!(exact.bounds(), Interval::of(&q(11, 12)));
        // Nothing relevant retrieved: 0 over a recall base, refused without one.
        let none = average_precision(&[0, 0], Some(3)).unwrap();
        assert_eq!(
            (none.exact(), none.bounds(), none.relevant_retrieved()),
            (Some(Rational::ZERO), Interval::of(&Rational::ZERO), 0)
        );
        assert!(outside(average_precision(&[0, 0], None)));
        assert!(outside(average_precision(&[], None)));
        assert!(outside(average_precision(&[1], Some(0))));
        assert!(outside(average_precision(&[1, 1], Some(1))));
        // The largest recall base: the sum over u64::MAX · 2^62 still fits.
        let thin = average_precision(&[1], Some(u64::MAX)).unwrap();
        assert_eq!(thin.exact(), Some(q(1, i128::from(u64::MAX))));
        assert!(thin.bounds().contains(&q(1, i128::from(u64::MAX))));
    }

    /// Seeded rankings: where the fraction fits, the bounds hold it and are a few units wide;
    /// past it, the exact value is `None` and the bounds still hold the sum's own enclosure.
    #[test]
    fn the_bounds_hold_the_exact_average_and_are_a_few_units_wide() {
        let mut s = Seed(20_261_222).stream("test.average_precision");
        let (mut fits, mut past) = (0, 0);
        for round in 0..400 {
            let n = if round % 4 == 0 {
                1000
            } else {
                1 + s.below(120).unwrap() as usize
            };
            let density = 1 + s.below(40).unwrap();
            let g: Vec<u64> = (0..n)
                .map(|_| u64::from(s.below(100).unwrap() < density) * (1 + s.below(3).unwrap()))
                .collect();
            let relevant = g.iter().filter(|&&x| x > 0).count() as u64;
            if relevant == 0 {
                continue;
            }
            let ap = average_precision(&g, Some(relevant + round % 3)).unwrap();
            let b = ap.bounds();
            let mut wide = b.lo();
            for _ in 0..4 {
                wide = next_up(wide);
            }
            assert!(b.hi() <= wide, "{n}: {b:?}");
            // In doubles, the same sum, which the bounds hold to well inside a part in 10^12.
            let mut k = 0.0;
            let f: f64 = g
                .iter()
                .enumerate()
                .filter(|(_, &x)| x > 0)
                .map(|(i, _)| {
                    k += 1.0;
                    k / (i as f64 + 1.0)
                })
                .sum::<f64>()
                / ap.over() as f64;
            assert!(b.lo() - 1e-12 <= f && f <= b.hi() + 1e-12, "{n}: {f} {b:?}");
            match ap.exact() {
                Some(x) => {
                    fits += 1;
                    assert!(b.contains(&x), "{n}: {x} {b:?}");
                }
                None => past += 1,
            }
        }
        assert!(fits > 100 && past > 20, "{fits} fit, {past} past");
    }

    /// The second scoring's inputs (0.8.14): a small average precision is held as tightly as a
    /// large one, and 24 relevant documents at ranks 11 to 89, whose precisions' denominators are
    /// coprime, pass `i128`.
    #[test]
    fn a_small_average_precision_is_as_narrow_and_a_short_one_can_pass_i128() {
        let ulps = |i: Interval| (i.hi() - i.lo()) / (i.lo().next_up() - i.lo());
        let mut g = vec![0; 1_000_000];
        g[999_999] = 1;
        let ap = average_precision(&g, None).unwrap();
        assert_eq!(ap.exact(), Some(q(1, 1_000_000)));
        assert!(ap.bounds().contains(&q(1, 1_000_000)) && ulps(ap.bounds()) <= 2.0);
        let ranks = [
            11, 13, 17, 19, 23, 25, 29, 31, 37, 41, 43, 47, 49, 53, 59, 61, 64, 67, 71, 73, 79, 81,
            83, 89,
        ];
        let mut g = vec![0; 89];
        for r in ranks {
            g[r - 1] = 1;
        }
        let ap = average_precision(&g, None).unwrap();
        assert_eq!(ap.exact(), None);
        assert!(ulps(ap.bounds()) <= 2.0, "{:?}", ap.bounds());
        let f: f64 = ranks
            .iter()
            .enumerate()
            .map(|(j, &i)| (j + 1) as f64 / i as f64)
            .sum::<f64>()
            / 24.0;
        assert!((ap.bounds().lo() - f).abs() < 1e-15 && (ap.bounds().hi() - f).abs() < 1e-15);
    }

    /// The second scoring's input (0.8.14): huge gains after small ones lower the scale only from
    /// where they enter, so the values before them keep every bit.
    #[test]
    fn huge_late_gains_leave_the_early_values_narrow() {
        let mut g = vec![1, 1, 1];
        g.extend(std::iter::repeat_n(u64::MAX, 1 << 20));
        let d = discounted_cumulated_gain(&g, 2).unwrap();
        let narrow = |i: &Interval| i.hi() - i.lo() <= i.hi() * 2f64.powi(-45);
        assert_eq!(
            (d[0], d[1]),
            (Interval::of(&q(1, 1)), Interval::of(&q(2, 1)))
        );
        // 2 + 1/log₂ 3, its one discounted term widened by its logarithms alone.
        assert!(
            d[2].hi() - d[2].lo() <= d[2].hi() * 2f64.powi(-46),
            "{:?}",
            d[2]
        );
        assert!(d[2].lo() > 2.6309 && d[2].hi() < 2.6310, "{:?}", d[2]);
        for (k, i) in d.iter().enumerate() {
            assert!(narrow(i), "{k}: {i:?}");
            assert!(k == 0 || d[k - 1].lo() <= i.lo(), "{k}");
        }
        assert!(d.last().unwrap().hi() < 2f64.powi(64 + 20));
    }

    #[test]
    fn cumulated_gain_is_their_cg_and_refuses_past_u64() {
        assert_eq!(
            cumulated_gain(&G).unwrap(),
            [3, 5, 8, 8, 8, 9, 11, 13, 16, 16]
        );
        assert_eq!(cumulated_gain(&[]).unwrap(), Vec::<u64>::new());
        assert_eq!(cumulated_gain(&[u64::MAX]).unwrap(), [u64::MAX]);
        assert!(matches!(
            cumulated_gain(&[u64::MAX, 1]),
            Err(Error::Overflow { .. })
        ));
    }

    #[test]
    fn discounted_cumulated_gain_is_their_dcg_at_every_base() {
        // Their DCG' at base 2, printed to two places.
        let dcg = discounted_cumulated_gain(&G, 2).unwrap();
        let printed = [3.0, 5.0, 6.89, 6.89, 6.89, 7.28, 7.99, 8.66, 9.61, 9.61];
        for (i, (&d, &p)) in dcg.iter().zip(&printed).enumerate() {
            assert!(prints(d, p), "rank {}: {d:?} against {p}", i + 1);
        }
        // The first two ranks and the fourth's discount are exact: 3, 3 + 2, and log₂ 4 = 2.
        assert_eq!(dcg[0], Interval::of(&q(3, 1)));
        assert!(dcg[1].contains(&q(5, 1)));
        let exact = discounted_cumulated_gain(&[1, 1, 0, 1, 0, 0, 0, 1], 2).unwrap();
        assert!(exact[3].contains(&q(5, 2)) && exact[7].contains(&q(17, 6)));
        // Base 3, by the 2002 rule: ranks 1 and 2 are not discounted, log₃ 3 = 1, log₃ 9 = 2.
        let three = discounted_cumulated_gain(&G, 3).unwrap();
        assert!(three[1].contains(&q(5, 1)) && three[2].contains(&q(8, 1)));
        let nine = discounted_cumulated_gain(&[0, 0, 0, 0, 0, 0, 0, 0, 3], 3).unwrap();
        assert_eq!(nine[8], Interval::of(&q(3, 2)));
        // Every interval narrow, and each irrational term against the doubles' logarithm.
        for base in [2u64, 3, 10, 16] {
            let d = discounted_cumulated_gain(&G, base).unwrap();
            let mut f = 0.0;
            for (rank, (&g, i)) in G.iter().zip(&d).enumerate() {
                let r = rank as f64 + 1.0;
                f += if r < base as f64 {
                    g as f64
                } else {
                    g as f64 / r.log(base as f64)
                };
                assert!(i.lo() - 1e-9 <= f && f <= i.hi() + 1e-9, "{base} {rank}");
                assert!(i.hi() - i.lo() < 1e-12, "{base} {rank}: {i:?}");
            }
        }
        // Until a discounted gain above 0 enters, DCG is CG exactly, the tightest interval: a base
        // past the ranking discounts nothing, and at base 10 the tenth gain is 0.
        let cg = cumulated_gain(&G).unwrap();
        for base in [10, 11, u64::MAX] {
            let d = discounted_cumulated_gain(&G, base).unwrap();
            for (i, &c) in d.iter().zip(&cg) {
                assert_eq!(*i, Interval::of(&q(i128::from(c), 1)), "{base}");
            }
        }
        let big = [u64::MAX; 3];
        let d = discounted_cumulated_gain(&big, 4).unwrap();
        assert_eq!(d[2], Interval::of(&q(3 * i128::from(u64::MAX), 1)));
        // Zeros first stay exactly 0; the largest gain stays finite.
        let late = discounted_cumulated_gain(&[0, 0, u64::MAX], 2).unwrap();
        assert_eq!(late[1], Interval::of(&Rational::ZERO));
        assert!(late[2].hi().is_finite() && late[2].lo() > 1.1e19);
        assert_eq!(
            discounted_cumulated_gain(&[], 2).unwrap(),
            Vec::<Interval>::new()
        );
        assert!(outside(discounted_cumulated_gain(&G, 1)));
        assert!(outside(discounted_cumulated_gain(&G, 0)));
    }

    /// Summed in fixed point, a value is widened by its logarithms, about 2^-46 of it, and by its
    /// additions far less, at every rank of a long ranking; it never falls, and never passes the
    /// cumulated gain.
    #[test]
    fn a_long_ranking_keeps_every_interval_narrow() {
        let mut s = Seed(7).stream("test.dcg");
        for base in [2, 3, 7, 1000] {
            let g: Vec<u64> = (0..10_000).map(|_| s.below(4).unwrap()).collect();
            let (d, cg) = (
                discounted_cumulated_gain(&g, base).unwrap(),
                cumulated_gain(&g).unwrap(),
            );
            for (k, (i, &c)) in d.iter().zip(&cg).enumerate() {
                assert!(
                    i.hi() - i.lo() <= i.hi() * 2f64.powi(-45),
                    "{base} {k}: {i:?}"
                );
                assert!(i.lo() <= c as f64, "{base} {k}");
                if k > 0 {
                    assert!(
                        d[k - 1].lo() <= i.lo() && d[k - 1].hi() <= i.hi(),
                        "{base} {k}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_normalized_gains_are_theirs_over_the_ideal_from_the_recall_base() {
        // nCG' exactly, the recall base given in any order and with zeros.
        let base = [1, 2, 3, 0, 1, 2, 3, 1, 2, 3, 1, 0];
        let n = normalized_cumulated_gain(&G, &base).unwrap();
        let want = [
            q(1, 1),
            q(5, 6),
            q(8, 9),
            q(8, 11),
            q(8, 13),
            q(3, 5),
            q(11, 16),
            q(13, 17),
            q(8, 9),
            q(16, 19),
        ];
        assert_eq!(n, want);
        // nDCG at base 2: their ideal DCG'_I at rank 6 is 10.528 (they print 10.52), and each
        // value is the quotient of the two DCGs, enclosed.
        let ideal = discounted_cumulated_gain(&IDEAL, 2).unwrap();
        assert!(prints(ideal[5], 10.53) && prints(ideal[7], 11.22));
        let nd = normalized_discounted_cumulated_gain(&G, &base, 2).unwrap();
        let dcg = discounted_cumulated_gain(&G, 2).unwrap();
        assert_eq!(nd[0], Interval::of(&Rational::ONE));
        assert_eq!(nd[1], Interval::of(&q(5, 6)));
        for ((n, d), i) in nd.iter().zip(&dcg).zip(&ideal) {
            assert!(n.lo() <= d.lo() / i.hi() && d.hi() / i.lo() <= n.hi());
            assert!(n.hi() - n.lo() < 1e-12);
        }
        // A ranking longer than the recall base: the ideal runs on with zeros.
        let long = normalized_cumulated_gain(&[0, 0, 0, 2], &[2]).unwrap();
        assert_eq!(
            long,
            [
                Rational::ZERO,
                Rational::ZERO,
                Rational::ZERO,
                Rational::ONE
            ]
        );
        let zero = normalized_discounted_cumulated_gain(&[0, 1], &[1], 2).unwrap();
        assert_eq!(zero[0], Interval::of(&Rational::ZERO));
        // A gain past the recall base's: above 1.
        assert_eq!(normalized_cumulated_gain(&[5], &[1]).unwrap(), [q(5, 1)]);
        for empty in [&[][..], &[0, 0][..]] {
            assert!(outside(normalized_cumulated_gain(&G, empty)));
            assert!(outside(normalized_discounted_cumulated_gain(&G, empty, 2)));
        }
        assert!(outside(normalized_discounted_cumulated_gain(&G, &base, 1)));
        assert!(matches!(
            normalized_cumulated_gain(&[u64::MAX, 1], &[1]),
            Err(Error::Overflow { .. })
        ));
    }
}

#[cfg(test)]
mod collection_bytes_tests {
    use super::*;
    use crate::ground::text::{hex, sha256};

    const E4: &[u8] = b"record 10\ncollection\ndocuments 1\n3\nlength 1\n8\n\
                        term 3\n0 1\nterm 3\n1 2\nterm 3\n2 2\nterm 3\n3 1\n";
    const E5: &[u8] = b"record 10\ncollection\ndocuments 1\n0\nlength 1\n0\n";
    const E6: &[u8] = b"record 10\ncollection\ndocuments 20\n18446744073709551615\n\
                        length 20\n18446744073709551615\n\
                        term 41\n18446744073709551615 18446744073709551615\n";
    const READ: &str = "a collection read from bytes";

    /// A record written here, apart from the crate's writer.
    fn rec(fields: &[(&str, &str)]) -> Vec<u8> {
        let mut out = Vec::new();
        for (name, value) in fields {
            out.extend(format!("{name} {}\n{value}\n", value.len()).into_bytes());
        }
        out
    }

    fn reason(read: Result<Collection, Error>) -> String {
        match read {
            Err(Error::OutsideDomain { operation, reason }) => {
                assert_eq!(operation, READ, "{reason}");
                reason
            }
            other => panic!("not refused as outside the domain: {other:?}"),
        }
    }

    fn of(documents: &[Vec<usize>]) -> Collection {
        let mut c = Collection::new();
        for d in documents {
            c.add(d).expect("added");
        }
        c
    }

    fn seeded(seed: u64, documents: usize) -> Vec<Vec<usize>> {
        let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        (0..documents)
            .map(|_| {
                let n = (next() % 9) as usize;
                (0..n)
                    .map(|_| match next() % 11 {
                        0 => usize::MAX,
                        1 => 0,
                        t => (next() % (t * 40)) as usize,
                    })
                    .collect()
            })
            .collect()
    }

    #[test]
    fn the_examples_are_written_byte_for_byte_and_named_by_their_digests() {
        let c = of(&[vec![0, 1, 1], vec![1, 2], vec![2, 2, 3]]);
        assert_eq!(c.bytes(), E4);
        assert_eq!(E4.len(), 90);
        assert_eq!(
            c.digest(),
            "1dbc11a4c58b7ca3e538f582390d6be451bd0b1d1449d6679a393c68a6b73553"
        );
        assert_eq!(c.digest(), hex(&sha256(E4)));
        assert_eq!(Collection::read(E4).expect("read"), c);
        // The functions of the module are the methods, under the names the bindings carry.
        assert_eq!(collection_bytes(&c), E4);
        assert_eq!(collection_digest(&c), c.digest());
        assert_eq!(collection_read(E4).expect("read"), c);
        assert_eq!(collection_read(b"record"), Collection::read(b"record"));
        let empty = Collection::new();
        assert_eq!(empty.bytes(), E5);
        assert_eq!(E5.len(), 46);
        assert_eq!(
            empty.digest(),
            "c77fa2969c5441642f5ad9f13d2843b3612f36dc6cdd5dba2e6feafcaaf66432"
        );
        assert_eq!(Collection::read(E5).expect("read"), empty);
        // Documents of no term: counted, and of no length.
        let blank = of(&[vec![], vec![]]);
        assert_eq!(
            blank.bytes(),
            rec(&[
                ("record", "collection"),
                ("documents", "2"),
                ("length", "0")
            ])
        );
        assert_eq!(Collection::read(&blank.bytes()).expect("read"), blank);
    }

    #[cfg(target_pointer_width = "64")]
    #[test]
    fn the_largest_counts_are_read_and_a_collection_that_was_read_is_safe_to_go_on_with() {
        assert_eq!(E6.len(), 136);
        let mut c = Collection::read(E6).expect("read");
        assert_eq!(c.bytes(), E6);
        assert_eq!(
            c.digest(),
            "581262e59bda3cea80c692e7ca9f79539de6d814b38ee56b3db738b5b75add42"
        );
        assert_eq!(
            (
                c.documents(),
                c.length(),
                c.containing(usize::MAX),
                c.terms()
            ),
            (u64::MAX, u64::MAX, u64::MAX, 1)
        );
        let before = c.clone();
        let one = of(&[vec![usize::MAX]]);
        assert!(matches!(c.merge(&one), Err(Error::Overflow { .. })));
        assert!(matches!(c.add(&[usize::MAX]), Err(Error::Overflow { .. })));
        assert!(matches!(c.add(&[]), Err(Error::Overflow { .. })));
        assert_eq!(c, before);
        // Scored: a value or a typed refusal, never a panic.
        let (k1, b) = (
            Rational::new(6, 5).expect("6/5"),
            Rational::new(3, 4).expect("3/4"),
        );
        for frac_bits in [0, 16, 62] {
            let score = c.bm25(
                &[usize::MAX, 0],
                &[usize::MAX, usize::MAX, 0],
                k1,
                b,
                frac_bits,
            );
            assert!(matches!(
                score,
                Ok(_) | Err(Error::Overflow { .. } | Error::OutsideDomain { .. })
            ));
            let docs: [&[usize]; 2] = [&[usize::MAX], &[0]];
            let top = c.rank(&[usize::MAX], docs, k1, b, frac_bits, 2);
            assert!(matches!(
                top,
                Ok(_) | Err(Error::Overflow { .. } | Error::OutsideDomain { .. })
            ));
        }
        // The other end: one document short of the largest, and it takes one more.
        let most = "18446744073709551614";
        let mut c = Collection::read(&rec(&[
            ("record", "collection"),
            ("documents", most),
            ("length", most),
            ("term", "7 18446744073709551614"),
        ]))
        .expect("read");
        c.add(&[7]).expect("the last document");
        assert_eq!(c.bytes(), {
            let most = "18446744073709551615";
            rec(&[
                ("record", "collection"),
                ("documents", most),
                ("length", most),
                ("term", "7 18446744073709551615"),
            ])
        });
    }

    #[test]
    fn a_collection_handed_over_at_any_cut_is_the_collection_made_in_one_piece() {
        for seed in 0..60u64 {
            let documents = seeded(seed, 6);
            let whole = of(&documents);
            assert_eq!(Collection::read(&whole.bytes()).expect("read"), whole);
            for cut in 0..=documents.len() {
                let first = of(&documents[..cut]);
                let rest = of(&documents[cut..]);
                let mut carried = Collection::read(&first.bytes()).expect("read");
                assert_eq!(carried.bytes(), first.bytes());
                for d in &documents[cut..] {
                    carried.add(d).expect("added");
                }
                assert_eq!(
                    carried.digest(),
                    whole.digest(),
                    "{documents:?} cut at {cut}"
                );
                let mut merged = Collection::read(&first.bytes()).expect("read");
                merged
                    .merge(&Collection::read(&rest.bytes()).expect("read"))
                    .expect("merged");
                assert_eq!(
                    merged.digest(),
                    whole.digest(),
                    "{documents:?} cut at {cut}"
                );
                // Equal values, equal bytes; different values, different bytes.
                assert_eq!(first == whole, first.bytes() == whole.bytes());
                assert_eq!(first == whole, first.digest() == whole.digest());
            }
        }
    }

    #[test]
    fn every_one_byte_change_and_every_truncation_is_refused_or_reads_to_those_bytes() {
        let total = |bytes: &[u8]| match Collection::read(bytes) {
            Ok(c) => assert_eq!(c.bytes(), bytes),
            Err(Error::OutsideDomain { operation, .. }) => assert_eq!(operation, READ),
            Err(e) => panic!("{e:?}"),
        };
        for example in [E4, E5, E6] {
            for at in 0..example.len() {
                total(&example[..at]);
                let mut changed = example.to_vec();
                for value in 0..=255u8 {
                    if value != example[at] {
                        changed[at] = value;
                        total(&changed);
                    }
                }
            }
        }
        let mut state = 0x2545_F491_4F6C_DD1Du64;
        for round in 0..2000 {
            let mut bytes = if round % 2 == 0 {
                Vec::new()
            } else {
                E4[..46].to_vec()
            };
            for _ in 0..(round % 61) {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                bytes.push(b"term 3\n0 1record cl 2456789\n-+/x"[(state % 32) as usize]);
            }
            total(&bytes);
        }
    }

    #[test]
    fn what_a_collection_read_from_bytes_refuses() {
        let head = |documents: &'static str, length: &'static str| {
            vec![
                ("record", "collection"),
                ("documents", documents),
                ("length", length),
            ]
        };
        let with = |documents: &'static str, length: &'static str, terms: &[&'static str]| {
            let mut fields = head(documents, length);
            fields.extend(terms.iter().map(|t| ("term", *t)));
            rec(&fields)
        };
        for bytes in [
            &b"record"[..],
            b"record 10\ncollection",
            b"record 1\n\xff\n",
        ] {
            assert_eq!(
                reason(Collection::read(bytes)),
                "its bytes are not ledger fields"
            );
        }
        // Another kind.
        assert_eq!(
            reason(Collection::read(b"record 10\npunkt-fold\nstop 1\n.\n")),
            "its first field is not `record collection`"
        );
        assert_eq!(
            reason(Collection::read(b"record 4\nrows\nnodes 1\n0\n")),
            "its first field is not `record collection`"
        );
        // A field missing, out of place or past the end.
        assert!(reason(Collection::read(&rec(&[
            ("record", "collection"),
            ("documents", "3"),
            ("term", "0 1")
        ])))
        .contains("`length` belongs"));
        assert!(reason(Collection::read(&rec(&[
            ("record", "collection"),
            ("length", "8"),
            ("documents", "3")
        ])))
        .contains("`documents` belongs"));
        let mut past = E4.to_vec();
        past.extend(b"x 1\ny\n");
        assert!(reason(Collection::read(&past)).contains("where the end belongs"));
        // A number that does not read, and one that is not the one spelling.
        assert!(
            reason(Collection::read(&with("18446744073709551616", "0", &[])))
                .contains("`documents` is not a whole number")
        );
        assert!(reason(Collection::read(&with("-1", "0", &[])))
            .contains("`documents` is not a whole number"));
        assert_eq!(
            reason(Collection::read(&with("00", "0", &[]))),
            "it does not write back to the same bytes"
        );
        assert_eq!(
            reason(Collection::read(&with("3", "8", &["00 1"]))),
            "it does not write back to the same bytes"
        );
        assert_eq!(
            reason(Collection::read(&with("3", "8", &["0 +1"]))),
            "it does not write back to the same bytes"
        );
        for term in [
            "0",
            "0  1",
            "0 1 ",
            "x 1",
            "0 x",
            "",
            "340282366920938463463374607431768211456 1",
            "0 18446744073709551616",
        ] {
            assert!(
                reason(Collection::read(&with("3", "8", &[term])))
                    .contains("`term` is not an index and a number of documents"),
                "{term:?}"
            );
        }
        // Out of order, or twice.
        assert!(reason(Collection::read(&with("3", "8", &["1 2", "0 1"])))
            .contains("the term 0 is out of order or twice"));
        assert!(reason(Collection::read(&with("3", "8", &["1 2", "1 2"])))
            .contains("the term 1 is out of order or twice"));
        // What a collection's own counting keeps: one forged record for each relation.
        assert!(reason(Collection::read(&with("3", "8", &["0 4"])))
            .contains("the term 0 is in 4 of 3 documents"));
        assert!(reason(Collection::read(&with("3", "8", &["0 0"])))
            .contains("the term 0 is in 0 of 3 documents"));
        assert!(reason(Collection::read(&with("3", "1", &["0 1", "1 1"])))
            .contains("`length` is 1; the terms' documents hold at least 2 terms"));
        assert!(reason(Collection::read(&with("0", "5", &[])))
            .contains("`length` is 5 where there is no document"));
        assert!(reason(Collection::read(&with("0", "0", &["0 1"])))
            .contains("the term 0 is in 1 of 0 documents"));
        // The controls.
        assert!(Collection::read(&with("3", "8", &["0 3"])).is_ok());
        assert!(Collection::read(&with("3", "2", &["0 1", "1 1"])).is_ok());
        assert!(Collection::read(&with("3", "0", &[])).is_ok());
    }
}

#[cfg(test)]
mod match_tests {
    use super::*;
    use crate::ground::pick::Verdict;

    const D3: [&[usize]; 3] = [&[0, 1, 1], &[1, 2], &[2, 2, 3]];
    const D5: [&[usize]; 5] = [&[0, 1], &[0, 1], &[2], &[3], &[4]];
    const D8: [&[usize]; 8] = [
        &[0, 0, 5],
        &[0, 5, 5, 5, 5, 5],
        &[1],
        &[2],
        &[3],
        &[4],
        &[6],
        &[7],
    ];
    const NONE: [&[usize]; 0] = [];

    fn collection(documents: &[&[usize]]) -> Collection {
        let mut c = Collection::new();
        for d in documents {
            c.add(d).unwrap();
        }
        c
    }

    fn q(n: i128, d: i128) -> Rational {
        Rational::new(n, d).unwrap()
    }

    fn whole(n: i128) -> Rational {
        Rational::integer(n)
    }

    fn above(margin: Rational) -> Rule {
        Rule::new(Some(Rational::ZERO), None, margin).unwrap()
    }

    fn plain(margin: Rational) -> Rule {
        Rule::new(None, None, margin).unwrap()
    }

    /// The match of documents against their own collection, at k1 = 6/5 and b = 3/4, checked.
    fn found(documents: &[&[usize]], query: &[usize], f: u32, rule: &Rule) -> Match {
        let c = collection(documents);
        let m = best_match(&c, query, documents, q(6, 5), q(3, 4), f, rule).unwrap();
        let reasons = verify_match(&c, query, documents, q(6, 5), q(3, 4), f, rule, &m).unwrap();
        assert_eq!(reasons, Vec::<String>::new());
        assert_eq!(m.bytes(), m.text().into_bytes());
        m
    }

    fn score(
        c: &Collection,
        query: &[usize],
        d: &[usize],
        k1: Rational,
        b: Rational,
        f: u32,
    ) -> i128 {
        let terms = match_terms(c, query, d, k1, b, f).unwrap();
        assert!(terms.windows(2).all(|w| w[0].0 < w[1].0) && terms.iter().all(|p| p.1 > 0));
        terms.iter().map(|p| p.1).sum()
    }

    fn scores(documents: &[&[usize]], query: &[usize], f: u32) -> Vec<i128> {
        let c = collection(documents);
        let one = |d: &&[usize]| score(&c, query, d, q(6, 5), q(3, 4), f);
        documents.iter().map(one).collect()
    }

    fn outside(result: Result<impl std::fmt::Debug, Error>, operation: &str) {
        match result {
            Err(Error::OutsideDomain { operation: o, .. }) => assert_eq!(o, operation),
            other => panic!("expected OutsideDomain of {operation}, found {other:?}"),
        }
    }

    fn overflows(result: Result<impl std::fmt::Debug, Error>) {
        assert!(matches!(result, Err(Error::Overflow { .. })), "{result:?}");
    }

    #[test]
    fn a_term_one_document_holds_chooses_it() {
        let m = found(&D3, &[0], 16, &above(Rational::ZERO));
        assert_eq!(scores(&D3, &[0], 16), [20885, 0, 0]);
        assert_eq!(
            m.text(),
            "rank-match\nslack 3\npick-decision\nabove 0\nat-least none\nmargin 3\noptions 3\nbest 20885\nverdict chosen\ntied 0\ngap 20885\ncarried 0 0:20885\n"
        );
        assert_eq!(m.bytes().len(), 135);
        assert_eq!(
            m.digest(),
            "99fc4ed9430db01a867287be76a560c5d1180f66cef2bccff30f0cae09a7b726"
        );
        let d = m.decision();
        assert_eq!(
            (m.slack(), d.choice(), d.gap()),
            (3, Some(0), Some(&whole(20885)))
        );
        assert_eq!(
            (d.verdict(), d.options(), m.scores()),
            (Verdict::Chosen, 3, vec![20885])
        );
        assert_eq!(m.carried(), &[vec![(0, 20885)]]);
    }

    #[test]
    fn a_term_in_most_documents_adds_nothing_and_matches_nothing() {
        let c = collection(&D3);
        let bm25 = |d: &&[usize]| c.bm25(&[1], d, q(6, 5), q(3, 4), 16).unwrap();
        assert_eq!(D3.iter().map(bm25).collect::<Vec<_>>(), [-29162, -24455, 0]);
        assert_eq!(scores(&D3, &[1], 16), [0, 0, 0]);
        let m = found(&D3, &[1], 16, &above(Rational::ZERO));
        let d = m.decision();
        assert_eq!(
            (m.slack(), d.verdict(), d.tied(), d.gap()),
            (0, Verdict::Nothing, &[][..], None)
        );
        assert_eq!(m.bytes().len(), 116);
        let nothing = "e21f1da562dcdfc3c923812ff3d4eb21107d615284a68d12bb0689851a9f3d62";
        assert_eq!(m.digest(), nothing);
        // An empty query scores every document 0 with no slack: the same text.
        let empty = found(&D3, &[], 16, &above(Rational::ZERO));
        assert_eq!((empty.slack(), empty.digest().as_str()), (0, nothing));
        assert_eq!(empty, m);
        // With no floor the three tie at 0, each carried by nothing.
        let m = found(&D3, &[1], 16, &plain(Rational::ZERO));
        let d = m.decision();
        assert_eq!(
            (d.best(), d.tied(), d.gap()),
            (Some(&whole(0)), &[0, 1, 2][..], None)
        );
        assert_eq!((d.verdict(), m.scores()), (Verdict::Tied, vec![0, 0, 0]));
        assert!(m
            .text()
            .ends_with("carried 0 none\ncarried 1 none\ncarried 2 none\n"));
        assert_eq!(m.bytes().len(), 162);
        assert_eq!(
            m.digest(),
            "f9f434a2c18ea4518cbf1f5ac0d7432a40c54c85366512dd613e3758b562995d"
        );
    }

    #[test]
    fn equal_documents_tie_and_are_never_picked_among() {
        let m = found(&D5, &[0], 16, &above(Rational::ZERO));
        assert_eq!(scores(&D5, &[0], 16), [12302, 12302, 0, 0, 0]);
        let d = m.decision();
        assert_eq!(
            (m.slack(), d.verdict(), d.choice()),
            (3, Verdict::Tied, None)
        );
        assert_eq!((d.tied(), d.gap()), (&[0, 1][..], Some(&whole(12302))));
        assert!(m.text().ends_with("carried 0 0:12302\ncarried 1 0:12302\n"));
        assert_eq!(m.bytes().len(), 153);
        assert_eq!(
            m.digest(),
            "159542872212874675e70bba782e28d54a3e71e9986b9f42b0fb18ab6a927579"
        );
    }

    #[test]
    fn a_lead_inside_the_slack_is_not_proved_and_all_tie() {
        // At one binary place document 0 scores 1 and the rest 0: within the slack of 3.
        assert_eq!(scores(&D8, &[0], 1), [1, 0, 0, 0, 0, 0, 0, 0]);
        let m = found(&D8, &[0], 1, &above(Rational::ZERO));
        let d = m.decision();
        assert_eq!(
            (m.slack(), d.tied(), d.gap()),
            (3, &[0, 1, 2, 3, 4, 5, 6, 7][..], None)
        );
        assert_eq!(m.carried()[0], vec![(0, 1)]);
        assert!(m.carried()[1..].iter().all(Vec::is_empty));
        assert_eq!(m.bytes().len(), 243);
        assert_eq!(
            m.digest(),
            "51484561c50f7dc7587f401a7eeeebe79937b022957bb037f7930f5abe41f5c0"
        );
        // At sixteen places the lead is proved.
        assert_eq!(scores(&D8, &[0], 16)[..3], [48311, 21612, 0]);
        let m = found(&D8, &[0], 16, &above(Rational::ZERO));
        let d = m.decision();
        assert_eq!(
            (d.verdict(), d.choice(), d.gap()),
            (Verdict::Chosen, Some(0), Some(&whole(26699)))
        );
        assert_eq!(m.bytes().len(), 135);
        assert_eq!(
            m.digest(),
            "9ec617481ed62a8b0532508197b92e7757572735b48dda5e11feaf5750a0ccb2"
        );
    }

    #[test]
    fn no_documents_is_nothing_and_is_not_refused() {
        let c = collection(&D3);
        let rule = above(Rational::ZERO);
        let m = best_match(&c, &[0], &NONE, q(6, 5), q(3, 4), 16, &rule).unwrap();
        let d = m.decision();
        assert_eq!(
            (m.slack(), d.options(), d.best(), d.verdict()),
            (3, 0, None, Verdict::Nothing)
        );
        assert_eq!(
            (m.carried().len(), m.scores().len(), m.bytes().len()),
            (0, 0, 119)
        );
        assert_eq!(
            m.digest(),
            "85770a2d20463a658df5910f829a876a319addc453023eb3e034a77e7fcb8cb3"
        );
        assert!(
            verify_match(&c, &[0], &NONE, q(6, 5), q(3, 4), 16, &rule, &m)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn the_floor_makes_a_tie_where_the_unfloored_score_has_a_leader() {
        let c = collection(&D3);
        let bm25 = |d: &&[usize]| c.bm25(&[3, 1, 0], d, q(6, 5), q(3, 4), 16).unwrap();
        assert_eq!(
            D3.iter().map(bm25).collect::<Vec<_>>(),
            [-8277, -24455, 20885]
        );
        assert_eq!(scores(&D3, &[3, 1, 0], 16), [20885, 0, 20885]);
        let rule = Rule::new(None, Some(Rational::ONE), Rational::ZERO).unwrap();
        let m = found(&D3, &[3, 1, 0], 16, &rule);
        let d = m.decision();
        assert_eq!(
            (m.slack(), d.tied(), d.gap()),
            (6, &[0, 2][..], Some(&whole(20885)))
        );
        assert_eq!(m.carried(), &[vec![(0, 20885)], vec![(3, 20885)]]);
        assert_eq!(m.bytes().len(), 153);
        assert_eq!(
            m.digest(),
            "ac53280fe928f2da7470a65129c335dd5b9c539d3cd3e8975725d37f4d2d3887"
        );
    }

    #[test]
    fn the_most_places_and_none() {
        // 48 places, k1 = 0 and b = 0, a term asked twice, and a margin that is a fraction.
        let c = collection(&D3);
        let (zero, rule) = (Rational::ZERO, above(q(1, 2)));
        let m = best_match(&c, &[0, 0, 3], &D3, zero, zero, 48, &rule).unwrap();
        assert!(verify_match(&c, &[0, 0, 3], &D3, zero, zero, 48, &rule, &m)
            .unwrap()
            .is_empty());
        let d = m.decision();
        assert_eq!(
            (m.slack(), d.rule().margin(), d.choice()),
            (9, &q(19, 2), Some(0))
        );
        assert_eq!(d.gap(), Some(&whole(207_437_373_454_487)));
        assert_eq!(m.carried(), &[vec![(0, 414_874_746_908_974)]]);
        let all = |d: &&[usize]| score(&c, &[0, 0, 3], d, zero, zero, 48);
        assert_eq!(
            D3.iter().map(all).collect::<Vec<_>>(),
            [414_874_746_908_974, 0, 207_437_373_454_487]
        );
        assert_eq!(m.bytes().len(), 168);
        assert_eq!(
            m.digest(),
            "33fdbb274e1631eb63864d1ca89338bd58c8a31d2cc2e5159f75bff02c2fd97c"
        );
        // No places: every part floors to 0 and the floor fails, though the slack is 9.
        assert_eq!(scores(&D3, &[0, 0, 3], 0), [0, 0, 0]);
        let m = found(&D3, &[0, 0, 3], 0, &above(Rational::ZERO));
        let d = m.decision();
        assert_eq!(
            (m.slack(), d.rule().margin(), d.verdict()),
            (9, &whole(9), Verdict::Nothing)
        );
        assert_eq!(m.bytes().len(), 116);
        assert_eq!(
            m.digest(),
            "e9b19505f73f4ca3f54aacc89315797ea9f5c03adc9f0f75e5af81f1be904ef8"
        );
        // A term that can add, held by the document, whose part is 0: no pair, and slack all the same.
        let huge = whole(1 << 100);
        assert_eq!(c.bm25(&[0], D3[0], huge, q(3, 4), 48).unwrap(), 0);
        assert_eq!(
            match_terms(&c, &[0], D3[0], huge, q(3, 4), 48).unwrap(),
            vec![]
        );
        assert_eq!(match_slack(&c, &[0]).unwrap(), 3);
    }

    #[test]
    fn the_slack_is_three_a_place_whose_term_can_add() {
        let c = collection(&D3);
        assert_eq!(match_slack(&c, &[0]).unwrap(), 3);
        assert_eq!(match_slack(&c, &[1]).unwrap(), 0); // in two documents of three
        assert_eq!(match_slack(&c, &[2]).unwrap(), 0);
        assert_eq!(match_slack(&c, &[3, 1, 0]).unwrap(), 6);
        assert_eq!(match_slack(&c, &[0, 0, 3]).unwrap(), 9);
        assert_eq!(match_slack(&c, &[usize::MAX]).unwrap(), 3); // a term never seen can add
        assert_eq!(match_slack(&c, &[]).unwrap(), 0);
        assert_eq!(match_slack(&Collection::new(), &[0, 1]).unwrap(), 0);
        // Exactly half the collection: not live.
        let half = collection(&[&[0], &[1]]);
        assert_eq!(match_slack(&half, &[0, 1, 2]).unwrap(), 3);
    }

    #[test]
    fn a_score_is_the_floored_parts_of_the_single_terms() {
        let queries: [&[usize]; 8] = [
            &[],
            &[0],
            &[1],
            &[0, 0, 3],
            &[3, 1, 0],
            &[5, 0],
            &[9],
            &[2, 2, 1, 0],
        ];
        let settings = [
            (Rational::ZERO, Rational::ZERO, 0),
            (q(6, 5), q(3, 4), 0),
            (q(6, 5), q(3, 4), 16),
            (whole(2), Rational::ONE, 48),
            (q(6, 5), Rational::ZERO, 16),
        ];
        let sets: [&[&[usize]]; 3] = [&D3, &D5, &D8];
        for documents in sets {
            let c = collection(documents);
            for query in queries {
                for (k1, b, f) in settings {
                    for d in documents.iter().chain(&[&[][..], &[9, 9, 0]]) {
                        let s = score(&c, query, d, k1, b, f);
                        let mut distinct = query.to_vec();
                        distinct.sort_unstable();
                        distinct.dedup();
                        let part = |t: &usize| {
                            let times = query.iter().filter(|x| *x == t).count() as i128;
                            times * c.bm25(&[*t], d, k1, b, f).unwrap().max(0)
                        };
                        assert_eq!(s, distinct.iter().map(part).sum::<i128>());
                        assert!(s >= 0 && s >= c.bm25(query, d, k1, b, f).unwrap());
                        if let [t] = query {
                            assert_eq!(s, c.bm25(&[*t], d, k1, b, f).unwrap().max(0));
                        }
                        // More places only sharpen: both scores lie within the slack below the real one.
                        let slack = i128::from(match_slack(&c, query).unwrap());
                        let fine = score(&c, query, d, k1, b, 48);
                        let scale = 1i128 << (48 - f);
                        assert!(s * scale <= fine + slack && (s + slack) * scale >= fine);
                    }
                }
            }
        }
    }

    #[test]
    fn the_decision_is_pick_decides_under_the_widened_rule() {
        let rules = [
            above(Rational::ZERO),
            plain(q(1, 2)),
            Rule::new(None, Some(whole(20000)), whole(10000)).unwrap(),
        ];
        let queries: [&[usize]; 6] = [&[], &[0], &[1], &[0, 0, 3], &[3, 1, 0], &[2, 5]];
        let sets: [&[&[usize]]; 3] = [&D3, &D5, &D8];
        for documents in sets {
            let c = collection(documents);
            for query in queries {
                for rule in &rules {
                    for f in [0, 3, 16] {
                        let m = found(documents, query, f, rule);
                        let s = scores(documents, query, f);
                        let slack = match_slack(&c, query).unwrap();
                        let margin = rule
                            .margin()
                            .checked_add(&whole(i128::from(slack)))
                            .unwrap();
                        let widened =
                            Rule::new(rule.above().copied(), rule.at_least().copied(), margin)
                                .unwrap();
                        let exact: Vec<Rational> = s.iter().map(|x| whole(*x)).collect();
                        assert_eq!(m.slack(), slack);
                        assert_eq!(m.decision(), &decide(&exact, &widened).unwrap());
                        let tied = m.decision().tied();
                        for (j, i) in tied.iter().enumerate() {
                            let terms =
                                match_terms(&c, query, documents[*i], q(6, 5), q(3, 4), f).unwrap();
                            assert_eq!(m.carried()[j], terms);
                            assert_eq!(m.scores()[j], s[*i]);
                        }
                        let best = s.iter().max().unwrap();
                        for (i, x) in s.iter().enumerate() {
                            let within = whole(best - x) <= margin;
                            assert!(tied.is_empty() || tied.contains(&i) == within);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_order_of_documents_and_of_the_query_changes_nothing_else() {
        // Term 4 is rarer than term 0, so document 4 leads; the margin takes documents 0 and 1 in.
        let rule = plain(whole(45000));
        let m = found(&D5, &[4, 0, 9], 16, &rule);
        assert_eq!(found(&D5, &[9, 4, 0], 16, &rule), m);
        assert_eq!(m.decision().tied(), &[0, 1, 4]);
        // The documents turned round: the same group at its new places.
        let turned: Vec<&[usize]> = D5.iter().rev().copied().collect();
        let c = collection(&D5);
        let t = best_match(&c, &[4, 0, 9], &turned, q(6, 5), q(3, 4), 16, &rule).unwrap();
        assert_eq!(t.decision().tied(), &[0, 3, 4]);
        assert_eq!(
            (t.slack(), t.decision().best()),
            (m.slack(), m.decision().best())
        );
        assert_eq!(
            t.carried(),
            &[
                m.carried()[2].clone(),
                m.carried()[1].clone(),
                m.carried()[0].clone()
            ]
        );
        // A document of no term that can add scores 0 whatever else it holds.
        assert_eq!(
            match_terms(&c, &[4, 0, 9], &[1, 1, 7, 8], q(6, 5), q(3, 4), 16).unwrap(),
            vec![]
        );
    }

    #[test]
    fn a_match_that_differs_in_any_part_is_found() {
        let c = collection(&D3);
        let query = [3, 1, 0];
        let rule = Rule::new(None, Some(Rational::ONE), Rational::ZERO).unwrap();
        let m = found(&D3, &query, 16, &rule);
        let d = m.decision();
        let reasons = |forged: &Match| {
            verify_match(&c, &query, &D3, q(6, 5), q(3, 4), 16, &rule, forged).unwrap()
        };
        assert!(reasons(&m).is_empty());
        let part = |rule: &Rule, options, best, tied: &[usize], gap| {
            Decision::new(rule.clone(), options, best, tied.to_vec(), gap).unwrap()
        };
        let (best, gap, held) = (d.best().copied(), d.gap().copied(), d.rule());
        let carried = m.carried().to_vec();
        let with = |decision: Decision| Match::new(m.slack(), decision, carried.clone()).unwrap();
        // The slack.
        assert!(!reasons(&Match::new(7, d.clone(), carried.clone()).unwrap()).is_empty());
        assert!(!reasons(&Match::new(0, d.clone(), carried.clone()).unwrap()).is_empty());
        // The rule: its margin, each floor.
        let rules = [
            Rule::new(None, Some(Rational::ONE), whole(7)).unwrap(),
            Rule::new(None, Some(Rational::ONE), whole(0)).unwrap(),
            Rule::new(Some(Rational::ONE), None, whole(6)).unwrap(),
            Rule::new(None, Some(Rational::ZERO), whole(6)).unwrap(),
            Rule::new(None, None, whole(6)).unwrap(),
        ];
        for other in &rules {
            assert!(!reasons(&with(part(other, 3, best, &[0, 2], gap))).is_empty());
        }
        // The options, the best, the gap.
        assert!(!reasons(&with(part(held, 4, best, &[0, 2], gap))).is_empty());
        assert!(!reasons(&with(part(held, 3, Some(whole(20886)), &[0, 2], gap))).is_empty());
        assert!(!reasons(&with(part(held, 3, best, &[0, 2], Some(whole(20884))))).is_empty());
        assert!(!reasons(&with(part(held, 3, best, &[0, 2], None))).is_empty());
        // The tied: one left out, one too many, another document.
        let one = Match::new(6, part(held, 3, best, &[0], gap), vec![carried[0].clone()]).unwrap();
        assert!(!reasons(&one).is_empty());
        let all = vec![carried[0].clone(), vec![], carried[1].clone()];
        assert!(
            !reasons(&Match::new(6, part(held, 3, best, &[0, 1, 2], gap), all).unwrap()).is_empty()
        );
        assert!(!reasons(&with(part(held, 3, best, &[0, 1], gap))).is_empty());
        // A carried pair: its sum, its term, a pair left out, a pair too many.
        for forged in [
            vec![vec![(0, 20884)], vec![(3, 20885)]],
            vec![vec![(0, 20885)], vec![(3, 20886)]],
            vec![vec![(1, 20885)], vec![(3, 20885)]],
            vec![vec![(7, 20885)], vec![(3, 20885)]],
            vec![vec![(3, 20885)], vec![(3, 20885)]],
            vec![vec![], vec![(3, 20885)]],
            vec![vec![(0, 20885), (1, 1)], vec![(3, 20885)]],
        ] {
            assert!(!reasons(&Match::new(6, d.clone(), forged).unwrap()).is_empty());
        }
        // The same match against other inputs.
        let other = |query: &[usize], f| {
            verify_match(&c, query, &D3, q(6, 5), q(3, 4), f, &rule, &m).unwrap()
        };
        // A term that cannot add may leave the query: the match is the same one.
        assert!(other(&[3, 0], 16).is_empty());
        assert!(!other(&[3], 16).is_empty());
        assert!(!other(&[0, 3, 3], 16).is_empty());
        assert!(!other(&query, 15).is_empty());
        assert!(
            !verify_match(&c, &query, &D3[..2], q(6, 5), q(3, 4), 16, &rule, &m)
                .unwrap()
                .is_empty()
        );
        assert!(!verify_match(
            &collection(&D5),
            &query,
            &D3,
            q(6, 5),
            q(3, 4),
            16,
            &rule,
            &m
        )
        .unwrap()
        .is_empty());
    }

    #[test]
    fn the_parameters_are_refused_as_bm25_refuses_them() {
        let (c, rule) = (collection(&D3), above(Rational::ZERO));
        let m = found(&D3, &[0], 16, &rule);
        let cases = [
            (Collection::new(), q(6, 5), q(3, 4), 16),
            (c.clone(), whole(-1), q(3, 4), 16),
            (c.clone(), q(6, 5), q(3, 2), 16),
            (c.clone(), q(6, 5), whole(-1), 16),
            (c.clone(), q(6, 5), q(3, 4), 49),
            (c.clone(), q(6, 5), q(3, 4), 62),
            (c.clone(), q(6, 5), q(3, 4), u32::MAX),
        ];
        for (c, k1, b, f) in cases {
            outside(match_terms(&c, &[0], D3[0], k1, b, f), "BM25");
            outside(best_match(&c, &[0], &D3, k1, b, f, &rule), "BM25");
            outside(verify_match(&c, &[0], &D3, k1, b, f, &rule, &m), "BM25");
            // The parameters are read even where there are no documents.
            outside(best_match(&c, &[0], &NONE, k1, b, f, &rule), "BM25");
            outside(verify_match(&c, &[0], &NONE, k1, b, f, &rule, &m), "BM25");
            assert!(c.bm25(&[0], D3[0], k1, b, f).is_err());
        }
        // A collection of no terms: a document that holds a query term has no length to stand against.
        let mut blank = Collection::new();
        blank.add(&[]).unwrap();
        let one = Rational::ONE;
        let docs: [&[usize]; 1] = [&[0]];
        outside(match_terms(&blank, &[0], &[0], one, one, 16), "BM25");
        outside(best_match(&blank, &[0], &docs, one, one, 16, &rule), "BM25");
        let nothing =
            Match::new(3, decide(&[whole(0)], &above(whole(3))).unwrap(), vec![]).unwrap();
        outside(
            verify_match(&blank, &[0], &docs, one, one, 16, &rule, &nothing),
            "BM25",
        );
        assert_eq!(
            match_terms(&blank, &[0], &[1], one, one, 16).unwrap(),
            vec![]
        );
        assert!(!match_terms(&blank, &[0], &[0], one, Rational::ZERO, 16)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn what_does_not_fit_is_refused() {
        let (c, rule) = (collection(&D3), above(Rational::ZERO));
        let m = found(&D3, &[0], 16, &rule);
        // The widened margin.
        let wide = above(whole(i128::MAX));
        overflows(best_match(&c, &[0], &D3, q(6, 5), q(3, 4), 16, &wide));
        overflows(verify_match(&c, &[0], &D3, q(6, 5), q(3, 4), 16, &wide, &m));
        // It fits where no term of the query can add.
        let m1 = best_match(&c, &[1], &D3, q(6, 5), q(3, 4), 16, &wide).unwrap();
        assert_eq!(
            (m1.slack(), m1.decision().rule().margin()),
            (0, &whole(i128::MAX))
        );
        // A product of the score, as BM25 refuses it, even for a document of no query term.
        let (huge, b) = (whole(i128::MAX), q(3, 4));
        overflows(c.bm25(&[0], D3[0], huge, b, 16));
        overflows(match_terms(&c, &[0], D3[0], huge, b, 16));
        overflows(match_terms(&c, &[0], &[2], huge, b, 16));
        overflows(best_match(&c, &[0], &D3, huge, b, 16, &rule));
        overflows(verify_match(&c, &[0], &D3, huge, b, 16, &rule, &m));
        let small = Rational::new(1, (1 << 100) + 1).unwrap();
        assert_eq!(
            match_terms(&c, &[0], D3[0], small, b, 16).unwrap(),
            vec![(0, 48296)]
        );
        // A margin that fits once widened, and a best less the margin that does not.
        let thin = above(Rational::new(1, (1 << 120) + 1).unwrap());
        overflows(best_match(&c, &[0], &D3, q(6, 5), q(3, 4), 16, &thin));
        // The checker returns the same refusal for a match claimed under that rule.
        let margin = thin.margin().checked_add(&whole(3)).unwrap();
        let widened = Rule::new(Some(Rational::ZERO), None, margin).unwrap();
        let best = Some(whole(20885));
        let claimed = Decision::new(widened, 3, best, vec![0], best).unwrap();
        let forged = Match::new(3, claimed, vec![vec![(0, 20885)]]).unwrap();
        overflows(verify_match(
            &c,
            &[0],
            &D3,
            q(6, 5),
            q(3, 4),
            16,
            &thin,
            &forged,
        ));
    }

    #[test]
    fn the_sizes_are_read_to_their_limits_and_refused_past_them() {
        let (c, rule) = (
            collection(&[&[0, 1, 2, 3, 4], &[5], &[6]]),
            plain(Rational::ZERO),
        );
        let (k1, b) = (q(6, 5), q(3, 4));
        let m = best_match(&c, &[0], &NONE, k1, b, 16, &rule).unwrap();
        // The query.
        let most = vec![0usize; MAX_MATCH_QUERY];
        let past = vec![0usize; MAX_MATCH_QUERY + 1];
        assert_eq!(match_slack(&c, &most).unwrap(), 3 * (1 << 16));
        assert_eq!(match_terms(&c, &most, &[0], k1, b, 16).unwrap().len(), 1);
        let full = best_match(&c, &most, &[[0]], k1, b, 16, &rule).unwrap();
        assert!(verify_match(&c, &most, &[[0]], k1, b, 16, &rule, &full)
            .unwrap()
            .is_empty());
        outside(match_slack(&c, &past), "a match");
        outside(match_terms(&c, &past, &[0], k1, b, 16), "a match");
        outside(best_match(&c, &past, &NONE, k1, b, 16, &rule), "a match");
        outside(
            verify_match(&c, &past, &NONE, k1, b, 16, &rule, &m),
            "a match",
        );
        // The documents: four terms each is the most the group may carry, five is past it.
        let four = vec![[0usize, 1, 2, 3]; MAX_MATCH_DOCUMENTS];
        let all = best_match(&c, &[0, 1, 2, 3, 4], &four, k1, b, 16, &rule).unwrap();
        assert_eq!(
            (all.decision().tied().len(), all.carried()[65535].len()),
            (1 << 16, 4)
        );
        assert!(
            verify_match(&c, &[0, 1, 2, 3, 4], &four, k1, b, 16, &rule, &all)
                .unwrap()
                .is_empty()
        );
        let five = vec![[0usize, 1, 2, 3, 4]; MAX_MATCH_DOCUMENTS];
        outside(
            best_match(&c, &[0, 1, 2, 3, 4], &five, k1, b, 16, &rule),
            "a match",
        );
        let blank = vec![[0usize; 0]; MAX_MATCH_DOCUMENTS + 1];
        outside(best_match(&c, &[0], &blank, k1, b, 16, &rule), "a match");
        outside(
            verify_match(&c, &[0], &blank, k1, b, 16, &rule, &m),
            "a match",
        );
        assert!(best_match(&c, &[0], &blank[1..], k1, b, 16, &rule).is_ok());
    }

    #[test]
    fn a_match_made_by_hand_is_held_to_its_form() {
        let rule = plain(Rational::ZERO);
        let tied = |n: usize| {
            let best = (n > 0).then_some(whole(1));
            Decision::new(rule.clone(), n, best, (0..n).collect(), None).unwrap()
        };
        let made = Match::new(
            u64::MAX,
            tied(2),
            vec![vec![(0, 1), (usize::MAX, i128::MAX - 1)], vec![]],
        )
        .unwrap();
        assert_eq!(
            (made.slack(), made.scores()),
            (u64::MAX, vec![i128::MAX, 0])
        );
        assert!(made
            .text()
            .starts_with("rank-match\nslack 18446744073709551615\npick-decision\n"));
        assert!(made.text().ends_with(&format!(
            "carried 0 0:1 {}:{}\ncarried 1 none\n",
            usize::MAX,
            i128::MAX - 1
        )));
        assert_eq!(made.digest().len(), 64);
        // One list for each tied document.
        outside(Match::new(0, tied(1), vec![]), "a match");
        outside(Match::new(0, tied(0), vec![vec![]]), "a match");
        // A sum above 0, the terms rising strictly.
        outside(Match::new(0, tied(1), vec![vec![(0, 0)]]), "a match");
        outside(Match::new(0, tied(1), vec![vec![(0, -1)]]), "a match");
        outside(
            Match::new(0, tied(1), vec![vec![(0, i128::MIN)]]),
            "a match",
        );
        outside(
            Match::new(0, tied(1), vec![vec![(1, 1), (0, 1)]]),
            "a match",
        );
        outside(
            Match::new(0, tied(1), vec![vec![(1, 1), (1, 1)]]),
            "a match",
        );
        // A sum that leaves i128.
        overflows(Match::new(0, tied(1), vec![vec![(0, i128::MAX), (1, 1)]]));
        // The sizes.
        let long: Vec<(usize, i128)> = (0..=MAX_MATCH_QUERY).map(|t| (t, 1)).collect();
        assert!(Match::new(0, tied(1), vec![long[1..].to_vec()]).is_ok());
        outside(Match::new(0, tied(1), vec![long.clone()]), "a match");
        assert!(Match::new(0, tied(4), vec![long[1..].to_vec(); 4]).is_ok());
        outside(
            Match::new(0, tied(5), vec![long[1..].to_vec(); 5]),
            "a match",
        );
        let many = Decision::new(
            rule.clone(),
            MAX_MATCH_DOCUMENTS + 1,
            Some(whole(1)),
            vec![],
            None,
        )
        .unwrap();
        outside(Match::new(0, many, vec![]), "a match");
        let most = Decision::new(
            rule.clone(),
            MAX_MATCH_DOCUMENTS,
            Some(whole(1)),
            vec![],
            None,
        )
        .unwrap();
        assert!(Match::new(0, most, vec![]).is_ok());
    }
}
