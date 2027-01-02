//! The memory run (LLD §9.6): the timing run's twin for memory. Each case is one piece of work,
//! the same in Rust, Python and JavaScript, and its line says how much memory the work took above
//! what was held before it began:
//!
//! ```text
//! memory rust <version> <case> peak <bytes> held <bytes>
//! ```
//!
//! - **peak**: the most bytes allocated at once while the work ran, above those allocated before;
//! - **held**: the bytes still allocated when it is done, while its result is alive.
//!
//! The cases: `forward`, the timing run's workload (`workload/mod.rs`) through every exact, float
//! and scaled pass; `stream`, an observed fold over table D5's 512 points added 1,000 times;
//! `stream-block`, the same with the points given as two blocks (`ground::block`), the inputs and
//! the classes; `result`, the first fold's result read, which compiles its lookup into a network;
//! `table-250` and
//! `table-1000`, an observed table of that many distinct inputs over a 64 × 64 domain; `tiling`,
//! TextTiling over 100,000 tokens of 997 terms, every fifth one left out: the block scores of
//! sequences of 20 tokens in blocks of 10, then the depth stage, smoothed once over a width of 2
//! with the conservative cutoff, boundaries 3 apart; `bm25`, a BM25 collection of 1,000 documents
//! of 100 tokens over 997 terms, then each document scored for a query of five terms; `rank`, the
//! same 1,000 documents ranked for that query in one call, the ten of highest score kept; `bayes`, the
//! same documents in four classes counted by a naive Bayes fold, each scored for every class, and
//! the fold compiled into its network; `lex`, a text of 2,000 sentences of twelve words in 100
//! paragraphs, split into its pieces and its words by `tests/lex-splitter.txt`, each word stemmed by
//! Porter's rules in `tests/lex-porter-1980.txt`, and the stems hashed into 2^16 signed slots;
//! `vectors`, the same 2,000 sentences as documents, each sentence's words stemmed, the stems hashed
//! into 4,096 signed slots, the counts read as int8 vectors given sparsely, each vector's cosine to
//! the first, and the vectors' digest; `vectors-int16`, the same counts read as int16 vectors, with
//! the same cosines and digest; `two-way`, a two-way fold of 2,000 rows of 100 columns, then its analysis; `permutation`, 999
//! arrangements drawn of 1,000 units in ten blocks of 100, a statistic computed at each, and their
//! p-value; `learning`, the perceptron for five passes over 1,000 points of 64 values in four
//! classes from a zero network, and Winnow's demotion for five passes over 1,000 points of 64 bits;
//! `averaged`, the averaged perceptron for the same five passes over the same 1,000 points; `rows`,
//! weighted rows of 2,000 nodes built from 100,000 edges, 50 from each node; `pagerank`, the
//! personalised PageRank of node 0 over those rows, its top 10, at d = 17/20; `bits`, 500 sets of
//! 10,000 members, the values of 50 attributes of 10 values each, member `m` in value
//! `(7919m + 104,729a + am) mod 10,007 mod 10` of attribute `a`; `gain`, three questions over those
//! sets from every member: each attribute's split of the candidates counted against its 10 sets,
//! its gain added to a choice fold, and the candidates narrowed in place to value 0 of the chosen
//! attribute; `ranking`, a ranking of 10,000 documents, document `i` of gain level `(7919i mod 101)
//! mod 10` of 0, 0, 0, 0, 0, 0, 0, 1, 2, 3, measured against a recall base of its gains and 1,000
//! more of 1: its average precision over that base, its DCG at base 2, and its nDCG; `mcnemar`,
//! the exact McNemar test of 2^20 wins against 2^20 + 1,024 losses, a walk of 2^20 steps, and of
//! 6 against 16; `punkt`, Punkt's type stage over a text of 100,000 tokens of 5,000 types, token
//! `i` the type `t` followed by `7919i mod 5,000`, with a full stop where `i mod 7` is 0: the fold
//! of the text, then its result; `likelihood`, the log-likelihood ratio of 10,000 pairs of words
//! among 1,000,000 tokens, pair `i` counted `i mod 97` times, its first word `97 + i` times and
//! its second `97 + i mod 89`, the last ratio kept; `punkt-token`, Punkt's token stage over the
//! `punkt` case's text with a capital `T` after each full stop and, where `i mod 11` is 5, the
//! numeral `i mod 13` for the type: the fold of the text, its result, and the text's marks;
//! `align`, two sequences of 1,000 tokens, token `i` of the first `t` followed by `i mod 97` and of
//! the second by `7i mod 89`: their least edit script, dropped, then their least script of
//! deletions and insertions only, a table of a byte a cell each time; and, held to a bound and not
//! printed, the script of 4,000,000 tokens against none, both ways round, each within a byte a
//! cell and 4 KiB, and `kitten` against `sitting` with each allocation of each script function in
//! turn not given, refused before any two tokens are compared, and with all given, made after 42;
//! `span`, the unit index of a text of 1 MiB at a stride of 64, and the cover and the nesting of
//! 100,000 spans, 50,000 nested pairs along a line of 1,000,000 positions;
//! `strict`, rows with strict ones decided and the answer checked: 64 rows of 8 numbers, row `r`'s
//! coefficient `j` being `7919·r·(j + 1) mod 7 − 3` and its right side `4 + r mod 5`, strict
//! where `r mod 3` is 0;
//! `collection-bytes`, a collection of one document of 65,536 terms written as ledger fields and
//! read back: the bytes, the fields read from them, the collection read, and the bytes it writes
//! to be compared. After it, with no case printed, the design's other figures for reading are
//! held: a Punkt fold of one type of a million bytes, a context fold with such a type and a pair,
//! one of 50,000 terminators, one of 100,000 abbreviations, and four forged records;
//! `scan-names`, the table of 20,000 names, `n` and the number `(7919 i + 104729) mod 1000003`;
//! `scan-matcher`, the matcher of that table under the class of `n` and the ten digits, and the
//! 20,000 hits of the names joined by spaces;
//! `pick`, a decision over 100,000 scores, score `i` being `(i mod 97)/7`, under a margin of 1,
//! then 100,000 seats shared out by 10,000 claims, claim `i` being `1 + i mod 89`, by each of the
//! methods of Hamilton, Jefferson and Webster, the decision and the three shares kept;
//! `tally-pairs`, the pairs at reach 5 under a budget of 8,192 entries over 100,000 tokens of 64
//! names, pushed 1,000 at a time, token `i` the name `w` followed by `⌊64 h / 2^32⌋` with
//! `h = 2654435761 i mod 2^32`; `tally-heavy`, the frequent tokens under 64 counters over 100,000
//! tokens of 1,000 names made the same way. Each of the two is run over the first 10,000 tokens
//! too, and may not peak at half as much again over the whole: a fold that held its input would;
//! `wide-64` and `wide-4096`, wide numbers under a budget of that many limbs: `h`, 2^64 − 59 raised
//! to half that many, a whole number of half the budget's limbs, got by squaring the fraction
//! 1/(2^64 − 59); then `h × h`, which fills the budget, divided by `h`, and its greatest common
//! divisor with `h`; the fraction `1/h` squared, taken from 1, and the two added to 1 again, a sum
//! whose working parts hold twice the budget;
//! `token`, the words and the sentences, as offsets, of a text of 1 MiB, the sentence
//! `Ab cd ef gh ij.` and a space 65,536 times, under the splitter of `tests/lex-splitter.txt`;
//! `claims`, a text of 50 declared numbers and 2,000 claims of ten nodes read, its
//! digest taken and its normal form of rows and clauses made, claim `i` being `not (xa <= k and
//! xb > k) or (xc = k implies xd != k) or not xe + xf < k` with `k = i mod 9` and the six numbers
//! `(i·m + m) mod 50` for `m` = 7, 11, 13, 17, 19, 23;
//! `horn`, a chain of 65,536 atoms, a fact for atom 0 and a rule from each atom to the next: the
//! rules, then what follows from them, both kept;
//! `score-confusion`, the table of true against given classes at the largest number of classes,
//! 1,024, over 100,000 items, item `i` of true class `7919i mod 1,024` given `i mod 1,024`: the
//! table, then its mean F1;
//! `components`, the connected parts of a ring of 100,000 nodes found from its rows, each node
//! with its label, its parent edge and its depth;
//! `sample`, the exact limits for 150 of 300 at `alpha = 1/20` on the grid `2^-16` under a budget
//! of 128 limbs, then the quantile at 3/4 by rule 8 of 100,000 values in order, value `i` being
//! `i/3`;
//! `fact-store`, a store of statements over a table of 1,000 names, `n` and the numbers 0 to 999,
//! its relation 1 allowed one value a subject, 100,000 statements put into it in their order,
//! statement `i` about name `i / 100`, by relation `i / 10 mod 10`, of the whole number `i mod 10`,
//! from source 0; `fact-merge`, that store joined with a second of the same statements from source
//! 1, each with an odd value denied, the findings of each kind counted (50,000 agreeing, 50,000
//! denied and 100,000 two values) and a page of 65,536 of the two values listed;
//! `match`, the BM25 case's 1,000 documents matched for its query of five terms in one call, under
//! a margin that takes every document into the tie group: the match, with the sum each term
//! carried for each document; `bayes-prefix`, a naive Bayes fold of 2^16 classes over 16 terms,
//! class `c` given one document of the one word `c mod 16`, and a document of the 16 terms in
//! order: the fewest words that prove its leading class at odds of 3, at 16 binary places, then
//! the check of that answer; `pattern-growth`, the automaton of `seq[star(class 97-98), a, class
//! 97-98 (10 times)]`, 2,049 states of 4 letters; `pattern-shared`, the automaton of
//! `seq[star(C), C (15 times)]`, `C` the class of the 512 symbols 0, 2, ..., 1,022, 17 states of
//! 1,024 letters, whose states share `C`'s ranges; `claim-record`, a check of a claim of 1 MiB
//! with 16 reasons of 64 bytes recorded, and its record written; `in-force`, the ruling in force
//! for a key among 8,192 rulings, a chain of 4,096 of that key and 4,096 of another, then the
//! check of that answer; `exposure`, 65,536 calls counted against 4,096 differing arguments, then
//! the plain recount. After it the run counts, with no line, 32,768 calls against 32,768 differing
//! arguments, the most that may be read, and their recount. Then `many-coders`, the agreement of
//! three coders over 65,536 categories, 100,000 items added by their labels, item `i` labelled
//! `i`, `7 i` and `13 i` modulo the categories, and its value; `block-test`, the block test of
//! 65,536 units in pairs, unit `i` of value `i mod 7` and weight 1 or −1 by turns, 100
//! arrangements drawn from seed 1 on the stream `memory`, under both tails;
//! `tally-association`, 100,000 associations of counts drawn from `h = 2654435761 i mod 2^32`,
//! each made with both enclosures, its bytes and its order against the one before, then dropped,
//! run also at 10,000 to peak the same; `meeting`, two rows of 100,000 entries in one unhashed
//! space of 2^20 slots counted, entry `k` of the first at slot `2 k` with the value `k − 50,000`
//! and of the second at slot `3 k` with 1, met, then the check of that meeting; `seed-choice`,
//! one weighted draw from 2^20 weights of 1 on the stream `choice` of seed 7, then the check of
//! that draw; `pairing`, a largest pairing of 65,536 pairs between sides of 4,096, left node `a`
//! with the right nodes `(17 a + 257 t) mod 4,096` for `t` below 16, then its check; `cheapest`,
//! a cheapest assignment of a table of side 128, cell `(i, j)` of cost `(7 i j + i + 3 j) mod
//! 101` and cell `(0, 0)` forbidden, then its check; `concept`, the 4,096 closed sets of the
//! table of 12 objects and 12 attributes in which object `g` has every attribute but `g`,
//! listed, then the check of that listing, and the base of 2,016 rules of the table of 64
//! objects and 64 attributes in which object `g` has attribute `g` alone, then the check of that
//! base; `align-runs`, two sequences of 1,000 tokens, token `i` of the first `t` followed by
//! `i mod 97` and of the second by `i mod 89`: their shared runs of at least 1 token, then the
//! overlap of their windows of 2; `strong`, the strongly connected parts of a ring of 100,000
//! nodes found from its rows, each node with its part, its two trees and the cycle through every
//! node, then the check of those parts; and `score-pairs`, a fold of pairs in order over the
//! largest number of distinct scores, 65,536, item `i` of 200,000 scored `(7919 i mod 65,536)/7`
//! and on the high side where `i` is even: the fold, then its pairs counted; `wide-sqrt-4096`, the
//! floor of the square root of 2^262,144 − 1, the largest number of 4,096 limbs, with its
//! remainder, then their check; `wide-nearest-4096`, the nearest float to
//! (2^262,144 − 1)/(2^262,144 − 3), a fraction of two parts of 4,096 limbs, then its check;
//! `wide-matrix-64`, a 64 × 64 matrix of whole entries below 2^20 at a budget of 64 limbs,
//! eliminated, solved for `b_i = i + 1` and both answers checked; and `wide-matrix-cap`, the same
//! on a 2 × 4 matrix of whole entries of 500 limbs at a budget of 1,024, whose minors take up to
//! 1,001 limbs. Both matrices' entries are read from the sequence
//! s ← 6364136223846793005 s + 1442695040888963407 mod 2^64 from s = 1: in the first each the
//! top 20 bits of the next value, in the second each 500 values, least significant first, the
//! last with its high bit set; and `num-exp`, exp(4,096) between two bounds at 65,536 places, the
//! heaviest enclosure, then its check, and exp(1/(3 · 2^24)) set against the sum of the first
//! five terms of its series, decided at the third evaluation, with a budget of 11; and
//! `pick-divisors`, 100,000 seats shared out by 10,000 claims, claim `i` being `2^64 + i mod 89`,
//! by each of the methods of Adams, Dean and Huntington, the three shares kept, Huntington's
//! comparisons past 128 bits.
//! Inputs are made before a case's count begins, as Python and JavaScript make theirs in their own
//! heaps, and the two texts are read from the repository's `tests/`.
//!
//! The bytes are counted by this binary's own global allocator, which counts each allocation and
//! passes it to the system's: they are the core's own, and the same on every 64-bit platform, so
//! `tests/memory-budget.txt` holds each case to a limit (`tools/memory.py --table`). It has no test
//! harness, and `cargo test` leaves it out:
//!
//! ```text
//! cargo test --release --all-features --locked --test memory
//! ```

mod workload;

use fastwsp::ground::align::{common_runs, diff_script, edit_script, overlap};
use fastwsp::ground::assign::{
    cheapest, matching, verify_cheapest, verify_matching, Assignment, Cheapest, Only,
};
use fastwsp::ground::bits::Bits;
use fastwsp::ground::block::Block;
use fastwsp::ground::fact::{merge, Fact, Found, Store, Value, MAX_FACTS, MAX_PAGE};
use fastwsp::ground::graph::{components, strong_check, strong_components, Rows};
use fastwsp::ground::lex::{
    block_scores, hashed_counts, pair_likelihood, tile, Cutoff, PunktContextFold, PunktFold,
    Splitter, SuffixRules,
};
use fastwsp::ground::logic::{self, Claims, Clauses, Formula};
use fastwsp::ground::lp::{feasible, verify_feasible, Feasible, Row};
use fastwsp::ground::net::{evaluate, scaled, Mode};
use fastwsp::ground::num::{
    exp_below, exp_fixed, verify_exp_fixed, BudgetEnd, ExpVerdict, Rational, MAX_EXP_ARGUMENT,
    MAX_EXP_EVALUATIONS, MAX_EXP_PLACES,
};
use fastwsp::ground::pattern::{Automaton, Pattern, MAX_STATES};
use fastwsp::ground::pick::{apportion, decide, Method, Rule};
use fastwsp::ground::scan::{Matcher, Names, MAX_NODES};
use fastwsp::ground::seed::{choose, verify_choice, Scale, Seed, MAX_CHOICES};
use fastwsp::ground::span::{cover, nest, Span, UnitIndex};
use fastwsp::ground::tally::{order, Association, HeavyFold, PairFold};
use fastwsp::ground::text::parse;
use fastwsp::ground::token::{sentences, words};
use fastwsp::ground::vec::{
    meet, verify_meeting, Coding, Family, Int16Vectors, Int8Vectors, Space,
};
use fastwsp::ground::wide::{
    check_nearest, check_root, eliminate, solve, verify_elimination, verify_solution, Matrix,
    Pivot, WideInteger, WideRational,
};
use fastwsp::know::infer::{horn_closure, HornRules};
use fastwsp::law::table::{Keep, Point, Role};
use fastwsp::make::concept::{concepts, implications, verify_basis, verify_listing, Context};
use fastwsp::make::data::{
    bayes_prefix, from_points, from_rule, verify_bayes_prefix, NaiveBayesFold, ObservedFold, Points,
};
use fastwsp::measure::ledger::{
    exposure, in_force, verify_exposure, verify_in_force, Claim, Ruling, Verdict, ZERO,
};
use fastwsp::measure::rank::{
    average_precision, best_match, discounted_cumulated_gain, normalized_discounted_cumulated_gain,
    pagerank, Collection,
};
use fastwsp::measure::sample::{proportion, quantile};
use fastwsp::measure::score::{Confusion, PairsFold, MAX_CLASSES, MAX_SCORES};
use fastwsp::measure::stat::{
    block_test, mcnemar, split_gain, verify_block_test, verify_many_coders, ChoiceFold,
    ManyCodersFold, Permutations, Tail, TwoWayFold,
};
use fastwsp::search::repair::{averaged_perceptron, perceptron, winnow, Winnow};
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use workload::{domain, networks, points};

/// The system's allocator, counting: the bytes allocated now, and the most at once since the last
/// reset; and, where asked, not giving one allocation, as an allocator that has run out does not.
struct Counting;

static NOW: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
/// While not 0, the number, counted from 1 in `ASKED`, of the one allocation that is not given.
static WITHHELD: AtomicUsize = AtomicUsize::new(0);
static ASKED: AtomicUsize = AtomicUsize::new(0);

/// Whether an allocation is given: every one is, but the one `WITHHELD` names.
fn given() -> bool {
    let withheld = WITHHELD.load(Relaxed);
    withheld == 0 || ASKED.fetch_add(1, Relaxed) + 1 != withheld
}

fn grew(by: usize) {
    let now = NOW.fetch_add(by, Relaxed) + by;
    PEAK.fetch_max(now, Relaxed);
}

// SAFETY: every call is passed unchanged to the system's allocator, but the one `WITHHELD` names,
// which is answered with null as a failed allocation is; only the counts are added.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if !given() {
            return std::ptr::null_mut();
        }
        // SAFETY: the caller's contract for `alloc`, passed on.
        let p = unsafe { System.alloc(layout) };
        if !p.is_null() {
            grew(layout.size());
        }
        p
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if !given() {
            return std::ptr::null_mut();
        }
        // SAFETY: the caller's contract for `alloc_zeroed`, passed on.
        let p = unsafe { System.alloc_zeroed(layout) };
        if !p.is_null() {
            grew(layout.size());
        }
        p
    }

    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        // SAFETY: the caller's contract for `dealloc`, passed on.
        unsafe { System.dealloc(p, layout) };
        NOW.fetch_sub(layout.size(), Relaxed);
    }

    unsafe fn realloc(&self, p: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        if !given() {
            return std::ptr::null_mut();
        }
        // SAFETY: the caller's contract for `realloc`, passed on.
        let q = unsafe { System.realloc(p, layout, size) };
        if !q.is_null() {
            if size >= layout.size() {
                grew(size - layout.size());
            } else {
                NOW.fetch_sub(layout.size() - size, Relaxed);
            }
        }
        q
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

/// The work's peak and held bytes, above those allocated before it began, and what it gives.
fn measure<T>(work: impl FnOnce() -> T) -> (usize, usize, T) {
    let start = NOW.load(Relaxed);
    PEAK.store(start, Relaxed);
    let out = work();
    let (peak, now) = (PEAK.load(Relaxed), NOW.load(Relaxed));
    (peak - start, now.saturating_sub(start), out)
}

/// How often two `Compared` tokens have been compared since the count was set.
static COMPARED: AtomicUsize = AtomicUsize::new(0);

/// A token that counts each comparison of two of its kind.
struct Compared(u8);

impl PartialEq for Compared {
    fn eq(&self, other: &Self) -> bool {
        COMPARED.fetch_add(1, Relaxed);
        self.0 == other.0
    }
}

impl Eq for Compared {}

fn print(case: &str, (peak, held): (usize, usize)) {
    println!(
        "memory rust {} {case} peak {peak} held {held}",
        env!("CARGO_PKG_VERSION")
    );
}

fn main() {
    let xs = points();
    let box_ = domain();
    let (peak, held, ()) = measure(|| {
        for (kind, net) in networks() {
            for mode in [Mode::Exact, Mode::Float] {
                for x in &xs {
                    black_box(evaluate(&net, x, mode).expect("the pass"));
                }
            }
            let whole = scaled(&net, &box_).unwrap_or_else(|e| panic!("{kind}: {e}"));
            for x in &xs {
                black_box(whole.forward(x).expect("the scaled pass"));
            }
        }
    });
    print("forward", (peak, held));

    let table = from_rule("D5", Some(Seed(20_261_204))).expect("table D5");
    let Points::Classes(d5) = &table.points else {
        panic!("D5 is a table of classes")
    };
    let (peak, held, fold) = measure(|| {
        let mut fold =
            ObservedFold::new(&table.domain, &table.classes, Keep::All).expect("the fold");
        for _ in 0..1000 {
            fold.add_all(d5, Role::Aim).expect("a block of D5's points");
        }
        fold
    });
    print("stream", (peak, held));
    let (peak, held, lookup) = measure(|| fold.result().expect("the fold's result"));
    print("result", (peak, held));
    drop((lookup, fold));

    let inputs: Vec<Rational> = d5.iter().flat_map(|(x, _)| x.iter().copied()).collect();
    let xs = Block::from_rationals(&[d5.len(), table.domain.len()], &inputs).expect("D5's inputs");
    let classes: Vec<i64> = d5
        .iter()
        .map(|(_, y)| i64::try_from(*y).expect("a class"))
        .collect();
    let ys = Block::from_i64(&[d5.len()], classes, 1).expect("D5's classes");
    let (peak, held, fold) = measure(|| {
        let mut fold =
            ObservedFold::new(&table.domain, &table.classes, Keep::All).expect("the fold");
        for _ in 0..1000 {
            fold.add_block(&xs, &ys, Role::Aim)
                .expect("D5's points as blocks");
        }
        fold
    });
    print("stream-block", (peak, held));
    drop(fold);

    let values: Vec<Rational> = (0..64).map(Rational::integer).collect();
    let square = vec![values.clone(), values];
    let classes: Vec<String> = ["a", "b", "c"].map(String::from).to_vec();
    for n in [250_i128, 1000] {
        let observed: Vec<Point> = (0..n)
            .map(|i| {
                let x = vec![Rational::integer(i % 64), Rational::integer(i / 64)];
                (x, usize::try_from(i % 3).expect("a class"))
            })
            .collect();
        let (peak, held, table) =
            measure(|| from_points(&square, &classes, &observed).expect("the observed table"));
        print(&format!("table-{n}"), (peak, held));
        drop(table);
    }

    let tokens: Vec<Option<usize>> = (0..100_000_usize)
        .map(|i| (i % 5 != 0).then_some(i * 7919 % 997))
        .collect();
    let (peak, held, tiling) = measure(|| {
        let scores: Vec<Rational> = block_scores(&tokens, 20, 10, 16)
            .expect("the block scores")
            .into_iter()
            .map(Rational::integer)
            .collect();
        tile(&scores, 2, 1, Cutoff::Conservative, 3).expect("the tiling")
    });
    print("tiling", (peak, held));
    drop(tiling);

    let documents: Vec<Vec<usize>> = (0..1_000_usize)
        .map(|j| (0..100).map(|i| (j * 7919 + i * 104_729) % 997).collect())
        .collect();
    let (k1, b) = (
        Rational::new(6, 5).expect("k1"),
        Rational::new(3, 4).expect("b"),
    );
    let (peak, held, ranked) = measure(|| {
        let mut collection = Collection::new();
        for d in &documents {
            collection.add(d).expect("a document");
        }
        let scores: Vec<i128> = documents
            .iter()
            .map(|d| {
                collection
                    .bm25(&[1, 17, 300, 512, 996], d, k1, b, 16)
                    .expect("a score")
            })
            .collect();
        (collection, scores)
    });
    print("bm25", (peak, held));
    let (collection, scores) = ranked;
    drop(scores);
    let (peak, held, top) = measure(|| {
        collection
            .rank(&[1, 17, 300, 512, 996], &documents, k1, b, 16, 10)
            .expect("a ranking")
    });
    print("rank", (peak, held));
    drop((collection, top));

    let (peak, held, bayes) = measure(|| {
        let mut fold = NaiveBayesFold::new(997, 4).expect("a fold");
        for (j, d) in documents.iter().enumerate() {
            fold.add(d, j % 4).expect("a document");
        }
        let scores: Vec<Vec<i128>> = documents
            .iter()
            .map(|d| fold.scores(d, 16).expect("the scores"))
            .collect();
        let network = fold.network(16).expect("the network");
        (fold, scores, network)
    });
    print("bayes", (peak, held));
    drop(bayes);

    let tests = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests");
    let read = |name: &str| std::fs::read_to_string(tests.join(name)).expect("a text of tests/");
    let splitter = Splitter::read(&read("lex-splitter.txt")).expect("the splitter");
    let rules = SuffixRules::read(&read("lex-porter-1980.txt")).expect("Porter's rules");
    let text = lex_text();
    let (peak, held, lexed) = measure(|| {
        let pieces = splitter.split(&text);
        let stems: Vec<String> = splitter
            .words(&text)
            .iter()
            .map(|w| rules.stem(w))
            .collect();
        let counts = hashed_counts(&stems, 1 << 16, true).expect("the counts");
        (pieces, stems, counts)
    });
    print("lex", (peak, held));
    drop(lexed);

    let documents: Vec<Vec<String>> = (0..2_000)
        .map(|j| sentence_words(j).iter().map(|w| rules.stem(w)).collect())
        .collect();
    let (peak, held, vectors) = measure(|| {
        let rows: Vec<Vec<(u64, i64)>> = documents
            .iter()
            .map(|d| hashed_counts(d, 4_096, true).expect("the counts"))
            .collect();
        let vectors = Int8Vectors::from_sparse(4_096, &rows).expect("the vectors");
        let cosines = vectors.cosines(0, &vectors, 16).expect("the cosines");
        let digest = vectors.digest();
        (vectors, cosines, digest)
    });
    print("vectors", (peak, held));
    drop(vectors);

    // The design's formula: two bytes a code and eight a scale, held by the vectors.
    let (peak, held, vectors) = measure(|| {
        let rows: Vec<Vec<(u64, i64)>> = documents
            .iter()
            .map(|d| hashed_counts(d, 4_096, true).expect("the counts"))
            .collect();
        let vectors = Int16Vectors::from_sparse(4_096, &rows).expect("the vectors");
        let cosines = vectors.cosines(0, &vectors, 16).expect("the cosines");
        let digest = vectors.digest();
        (vectors, cosines, digest)
    });
    assert!(held >= 2 * 4_096 * documents.len() + 8 * documents.len());
    print("vectors-int16", (peak, held));
    drop(vectors);

    let rows: Vec<Vec<Rational>> = (0..2_000_i128)
        .map(|i| {
            (0..100)
                .map(|j| Rational::integer((i * 7919 + j * 104_729) % 997))
                .collect()
        })
        .collect();
    let (peak, held, analysed) = measure(|| {
        let mut fold = TwoWayFold::new(100).expect("a fold");
        for row in &rows {
            fold.add_row(row).expect("a row");
        }
        let analysis = fold.result().expect("the analysis");
        (fold, analysis)
    });
    print("two-way", (peak, held));
    drop(analysed);

    let (peak, held, tested) = measure(|| {
        let test = Permutations::new(&[100; 10], 999, Seed(7), "memory").expect("the test");
        let statistics: Vec<Rational> = (0..test.count())
            .map(|k| {
                let a = test.arrangement(k).expect("an arrangement");
                Rational::integer(a.iter().enumerate().map(|(i, &u)| (i * u) as i128).sum())
            })
            .collect();
        let observed = Rational::integer((0..1_000_i128).map(|i| i * i).sum());
        let p = test.p_value(&observed, &statistics).expect("the p-value");
        (test, p)
    });
    print("permutation", (peak, held));
    drop(tested);

    let (counted, bits) = learning_points();
    let start = parse("arch 64-4 linear").expect("a zero network");
    let (peak, held, learned) = measure(|| {
        let p = perceptron(&start, &counted, 5).expect("the perceptron");
        let w = winnow(
            &bits,
            Rational::integer(2),
            Rational::integer(32),
            Winnow::Demote,
            5,
        )
        .expect("Winnow");
        (p, w)
    });
    print("learning", (peak, held));
    drop(learned);

    let (peak, held, averaged) =
        measure(|| averaged_perceptron(&start, &counted, 5).expect("the averaged perceptron"));
    print("averaged", (peak, held));
    drop(averaged);

    let edges: Vec<(usize, usize, u64)> = (0..2_000_usize)
        .flat_map(|u| {
            (0..50_usize).map(move |i| {
                (
                    u,
                    (u * 7919 + i * 104_729) % 2_000,
                    1 + ((u + i) % 5) as u64,
                )
            })
        })
        .collect();
    let (peak, held, rows) = measure(|| Rows::from_counts(2_000, &edges).expect("the rows"));
    print("rows", (peak, held));
    let d = Rational::new(17, 20).expect("d");
    let (peak, held, ranked) =
        measure(|| pagerank(&rows, &[(0, Rational::ONE)], &d, 10, 1_000).expect("the ranking"));
    print("pagerank", (peak, held));
    drop((rows, ranked));

    let value = |m: usize, a: usize| (m * 7919 + a * 104_729 + m * a) % 10_007 % 10;
    let lists: Vec<Vec<usize>> = (0..500_usize)
        .map(|s| {
            (0..10_000_usize)
                .filter(|&m| value(m, s / 10) == s % 10)
                .collect()
        })
        .collect();
    let (peak, held, sets) = measure(|| {
        lists
            .iter()
            .map(|l| Bits::from_members(10_000, l).expect("a set"))
            .collect::<Vec<_>>()
    });
    print("bits", (peak, held));
    drop(lists);
    let (peak, held, alive) = measure(|| {
        let mut alive = Bits::full(10_000).expect("the candidates");
        for _ in 0..3 {
            let mut fold = ChoiceFold::new();
            for a in 0..50 {
                let counts: Vec<u64> = (0..10)
                    .map(|v| {
                        alive
                            .intersection_count(&sets[10 * a + v])
                            .expect("a count") as u64
                    })
                    .collect();
                fold.add(&split_gain(&counts).expect("a gain"))
                    .expect("the fold");
            }
            let a = fold.choice().expect("a choice").best()[0];
            alive.intersect_with(&sets[10 * a]).expect("the answer");
        }
        alive
    });
    print("gain", (peak, held));
    drop((sets, alive));

    let level = [0, 0, 0, 0, 0, 0, 0, 1, 2, 3];
    let gains: Vec<u64> = (0..10_000_usize)
        .map(|i| level[i * 7919 % 101 % 10])
        .collect();
    let mut recall_base = gains.clone();
    recall_base.extend([1; 1000]);
    let relevant = recall_base.iter().filter(|&&g| g > 0).count() as u64;
    let (peak, held, measured) = measure(|| {
        (
            average_precision(&gains, Some(relevant)).expect("the average precision"),
            discounted_cumulated_gain(&gains, 2).expect("the DCG"),
            normalized_discounted_cumulated_gain(&gains, &recall_base, 2).expect("the nDCG"),
        )
    });
    print("ranking", (peak, held));
    drop((gains, recall_base, measured));

    let (peak, held, _tested) = measure(|| {
        (
            mcnemar(1 << 20, (1 << 20) + 1024).expect("the test"),
            mcnemar(6, 16).expect("the test"),
        )
    });
    print("mcnemar", (peak, held));

    let splitter = Splitter::read(&read("lex-splitter.txt")).expect("the splitter");
    let text = (0..100_000_usize)
        .map(|i| format!("t{}{}", i * 7919 % 5000, if i % 7 == 0 { "." } else { "" }))
        .collect::<Vec<_>>()
        .join(" ");
    let (peak, held, types) = measure(|| {
        let mut fold = PunktFold::new(&splitter);
        fold.add(&text).expect("the text counted");
        fold.result().expect("the types")
    });
    assert_eq!((types.tokens(), types.types().len()), (100_000, 5000));
    print("punkt", (peak, held));
    drop((text, types));

    let (peak, held, last) = measure(|| {
        let mut last = None;
        for i in 0..10_000_u64 {
            last = Some(pair_likelihood(i % 97, 97 + i, 97 + i % 89, 1_000_000).expect("a pair"));
        }
        last.expect("the last ratio")
    });
    assert_eq!(last.counts(), (8, 10_096, 120, 989_904));
    print("likelihood", (peak, held));

    let text = (0..100_000_usize)
        .map(|i| {
            let stop = if i % 7 == 0 { "." } else { "" };
            if i % 11 == 5 {
                format!("{}{stop}", i % 13)
            } else {
                format!(
                    "{}{}{stop}",
                    if i % 7 == 1 { 'T' } else { 't' },
                    i * 7919 % 5000
                )
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    let (peak, held, (context, marks)) = measure(|| {
        let mut fold = PunktContextFold::new(&splitter, &[] as &[&str]).expect("the fold");
        fold.add(&text).expect("the text counted");
        let context = fold.result().expect("the context");
        let marks = context.marks(&text);
        (context, marks)
    });
    assert_eq!((context.tokens(), marks.len()), (100_000, 14_286));
    print("punkt-token", (peak, held));
    drop((context, marks));

    let first: Vec<String> = (0..1_000_usize).map(|i| format!("t{}", i % 97)).collect();
    let second: Vec<String> = (0..1_000_usize)
        .map(|i| format!("t{}", i * 7 % 89))
        .collect();
    let (peak, held, costs) = measure(|| {
        let edit = edit_script(&first, &second, u64::MAX)
            .expect("the edit script")
            .cost();
        let diff = diff_script(&first, &second, u64::MAX).expect("the diff script");
        (edit, diff.cost(), diff.kept())
    });
    assert_eq!(costs, (985, 1_640, 180));
    print("align", (peak, held));
    // A script's table is a byte a cell and its two rows of counts run along the shorter
    // sequence, so its peak is the same whichever of the two sequences is the long one.
    let long = vec![1_u8; 4_000_000];
    let none: [u8; 0] = [];
    let (tall, _, tall_cost) = measure(|| {
        edit_script(&long, &none, u64::MAX)
            .expect("a script")
            .cost()
    });
    let (wide, _, wide_cost) = measure(|| {
        edit_script(&none, &long, u64::MAX)
            .expect("a script")
            .cost()
    });
    assert_eq!((tall_cost, wide_cost), (4_000_000, 4_000_000));
    assert!(
        tall <= 4_000_001 + 4_096,
        "a script of 4,000,000 tokens against none: {tall}"
    );
    assert!(
        wide <= 4_000_001 + 4_096,
        "a script of none against 4,000,000 tokens: {wide}"
    );
    drop(long);
    // Each work of a script is known before its first cell: with each of its allocations in turn
    // not given, both script functions are refused before any two tokens are compared, and with
    // every allocation given they make their scripts.
    for script in [edit_script::<Compared>, diff_script::<Compared>] {
        let first: Vec<Compared> = b"kitten".iter().map(|&b| Compared(b)).collect();
        let second: Vec<Compared> = b"sitting".iter().map(|&b| Compared(b)).collect();
        let mut withheld = 1;
        loop {
            COMPARED.store(0, Relaxed);
            ASKED.store(0, Relaxed);
            WITHHELD.store(withheld, Relaxed);
            let made = script(&first, &second, u64::MAX);
            WITHHELD.store(0, Relaxed);
            let compared = COMPARED.load(Relaxed);
            match made {
                Ok(made) => {
                    assert!(withheld > 1 && made.cost() > 0 && compared == 42);
                    break;
                }
                Err(fastwsp::Error::OutsideDomain { reason, .. }) => assert!(
                    compared == 0 && reason.ends_with("cannot be reserved"),
                    "allocation {withheld} not given: refused after {compared} comparisons, {reason}"
                ),
                Err(other) => panic!("allocation {withheld} not given: {other}"),
            }
            withheld += 1;
        }
    }
    drop((splitter, text));

    let mut text = "aé€😀z".repeat(95_325);
    text.push('a');
    let spans: Vec<Span> = (0..50_000_usize)
        .flat_map(|i| {
            let outer = Span::new(20 * i, 20 * i + 10, (i % 7) as u32).expect("a span");
            let inner = Span::new(20 * i + 2, 20 * i + 5, 7 + (i % 3) as u32).expect("a span");
            [outer, inner]
        })
        .collect();
    let (peak, held, (index, runs, nesting)) = measure(|| {
        let index = UnitIndex::new(&text, 64).expect("the index");
        let runs = cover(1_000_000, &spans).expect("the cover");
        let nesting = nest(&spans).expect("the nesting");
        (index, runs, nesting)
    });
    assert_eq!(
        (text.len(), index.marks(), runs.count()),
        (1 << 20, 16_384, 200_000)
    );
    assert_eq!(nesting.forest().map(|forest| forest.len()), Some(100_000));
    print("span", (peak, held));
    drop((text, spans, index, runs, nesting));

    let rows: Vec<Row> = (0..64_i128)
        .map(|r| {
            let a = (0..8_i128).map(|j| Rational::integer(r * (j + 1) * 7919 % 7 - 3));
            (a.collect(), Rational::integer(4 + r % 5))
        })
        .collect();
    let marks: Vec<bool> = (0..64).map(|r| r % 3 == 0).collect();
    let (peak, held, answer) = measure(|| {
        let answer = feasible(&rows, &marks).expect("the rows decided");
        let reasons = verify_feasible(&rows, &marks, &answer).expect("the answer checked");
        assert!(reasons.is_empty(), "{reasons:?}");
        answer
    });
    assert!(matches!(&answer, Feasible::Point { gap, .. } if *gap == Rational::ONE));
    // The bound the design states for the peak of m rows of n numbers: held here, and over
    // every small shape with right sides that give a point and that give none.
    let bound = |m: usize, n: usize| {
        32 * (m + 1) * (n + 3) + 64 * (n + 1) * (m + n + 3) + 32 * (3 * m + 8 * n + 12)
    };
    assert!(peak <= bound(64, 8), "the peak {peak} is past the bound");
    print("strict", (peak, held));
    let mut kinds = [0_usize; 2];
    for (m, n, shift) in (0..=12)
        .flat_map(|m| (0..=6).map(move |n| (m, n)))
        .flat_map(|(m, n)| [4_i128, 0, -4].map(|shift| (m, n, shift)))
    {
        let rows: Vec<Row> = (0..m as i128)
            .map(|r| {
                let a = (0..n as i128).map(|j| Rational::integer(r * (j + 1) * 7919 % 7 - 3));
                (a.collect(), Rational::integer(shift + r % 5 - 2))
            })
            .collect();
        let marks: Vec<bool> = (0..m).map(|r| r % 3 == 0).collect();
        let (peak, _, answer) = measure(|| feasible(&rows, &marks).expect("the rows decided"));
        assert!(
            peak <= bound(m, n),
            "{m} rows of {n}: {peak} is past the bound"
        );
        kinds[usize::from(matches!(answer, Feasible::Point { .. }))] += 1;
    }
    assert!(kinds.iter().all(|&k| k > 50), "{kinds:?}");
    // The two corners of the limit of 1,048,576 numbers, where the bound is largest: the most
    // rows there may be, of no variable, with a point and with none; and one row of the most
    // numbers there may be.
    for (m, n, side, point) in [
        (349_523_usize, 0_usize, 1_i128, true),
        (349_523, 0, 0, false),
        (1, 1_020, 1, true),
        (1, 1_020, 0, false),
    ] {
        let rows: Vec<Row> = (0..m)
            .map(|_| (vec![Rational::ZERO; n], Rational::integer(side)))
            .collect();
        let marks = vec![true; m];
        let (peak, _, answer) = measure(|| feasible(&rows, &marks).expect("the rows decided"));
        assert_eq!(
            matches!(answer, Feasible::Point { .. }),
            point,
            "{m} rows of {n}"
        );
        assert!(
            peak <= bound(m, n),
            "{m} rows of {n}: {peak} is past the bound {}",
            bound(m, n)
        );
    }

    let document: Vec<usize> = (0..65_536).collect();
    let mut written = Collection::new();
    written.add(&document).expect("the document added");
    drop(document);
    let length = written.bytes().len();
    let (peak, held, read) = measure(|| {
        let bytes = written.bytes();
        Collection::read(&bytes).expect("the collection read")
    });
    assert_eq!((read.terms(), read.documents()), (65_536, 1));
    assert_eq!(read, written);
    // The design's formula: beside the bytes read and the collection built, twice the record's
    // length and six string headers a field, the fields being 3 and one a term.
    let fields = 3 + read.terms();
    assert!(peak <= held + 3 * length + 6 * std::mem::size_of::<String>() * fields);
    print("collection-bytes", (peak, held));

    // What reading costs where a record is one long field, or is forged: the design's figures,
    // each beside the bytes read and the value built. No case of its own is printed.
    let record = |fields: &[(&str, &str)]| {
        let mut out = Vec::new();
        for (name, value) in fields {
            out.extend(format!("{name} {}\n{value}\n", value.len()).into_bytes());
        }
        out
    };
    let long = "x".repeat(1_000_000);
    let spaces = " ".repeat(1_000_000);
    let types = |stop: &str, last: (&str, &str)| {
        record(&[
            ("record", "punkt-fold"),
            ("stop", stop),
            ("alternative", "99/100"),
            ("threshold", "3/10"),
            ("tokens", "1"),
            ("periods", "0"),
            last,
        ])
    };
    let context = |terminators: &str, abbreviations: &str, number: &str, rest: &[(&str, &str)]| {
        let mut fields = vec![
            ("record", "punkt-context-fold"),
            ("stop", "!"),
            ("terminators", terminators),
            ("abbreviations", abbreviations),
            ("collocation", "197/25"),
            ("starter", "30"),
            ("ordinals", "no"),
            ("tokens", "2"),
            ("sure", "0"),
            ("number", number),
        ];
        fields.extend_from_slice(rest);
        record(&fields)
    };
    // A value's record of one long type: under six times its length.
    let bytes = types(".", ("type", &format!("0 1 {long}")));
    let (peak, held, read) = measure(|| PunktFold::read(&bytes).expect("the fold read"));
    assert_eq!(read.distinct(), 1);
    assert!(peak <= held + 6 * bytes.len());
    drop(read);
    let bytes = context(
        "! . ?",
        "",
        "0 0 0",
        &[
            ("type", "1 0 2 a"),
            ("type", &format!("1 0 2 {long}")),
            ("pair", &format!("1 a {long}")),
        ],
    );
    let (peak, held, read) = measure(|| PunktContextFold::read(&bytes).expect("the fold read"));
    assert_eq!((read.distinct(), read.pairs()), (2, 1));
    assert!(peak <= held + 6 * bytes.len());
    drop(read);
    // A list is the costliest field: 50,000 terminators, and 100,000 abbreviations, each a
    // value's record, under twelve times its length.
    let mut marks: Vec<char> = (0x21u32..0x30000)
        .filter_map(char::from_u32)
        .filter(|c| !c.is_alphanumeric() && !c.is_whitespace() && !c.is_control())
        .take(50_000)
        .collect();
    marks.sort_unstable();
    assert_eq!((marks.len(), marks[0]), (50_000, '!'));
    let list = marks
        .iter()
        .map(char::to_string)
        .collect::<Vec<_>>()
        .join(" ");
    let bytes = context(&list, "", "0 0 0", &[]);
    let (peak, held, read) = measure(|| PunktContextFold::read(&bytes).expect("the fold read"));
    assert_eq!(read.bytes(), bytes);
    assert!(peak <= held + 12 * bytes.len());
    drop(read);
    let list = (0..100_000)
        .map(|i| format!("a{i:06}"))
        .collect::<Vec<_>>()
        .join(" ");
    let bytes = context("! . ?", &list, "0 0 0", &[]);
    let (peak, held, read) = measure(|| PunktContextFold::read(&bytes).expect("the fold read"));
    assert_eq!(read.bytes(), bytes);
    assert!(peak <= held + 12 * bytes.len());
    drop(read);
    // A forged field of a million spaces, or a full stop that is a long list, is refused under
    // six times the record's length, the refusal's own words among them.
    let stops = ". ".repeat(500_000) + ".";
    for (bytes, types_fold) in [
        (
            context(
                "! . ?",
                "",
                "0 0 0",
                &[("type", "1 0 2 a"), ("pair", &spaces)],
            ),
            false,
        ),
        (context("! . ?", "", &spaces, &[]), false),
        (types(&stops, ("type", "0 1 a")), true),
        (types(".", ("type", &spaces)), true),
    ] {
        let (peak, _, refused) = measure(|| {
            if types_fold {
                PunktFold::read(&bytes).is_err()
            } else {
                PunktContextFold::read(&bytes).is_err()
            }
        });
        assert!(refused);
        assert!(peak <= 6 * bytes.len(), "{peak} of {}", bytes.len());
    }
    drop((context, marks));

    let names: Vec<String> = (0..20_000_usize)
        .map(|i| format!("n{}", (i * 7919 + 104_729) % 1_000_003))
        .collect();
    let (peak, held, table) = measure(|| Names::new(&names, MAX_NODES).expect("the table"));
    assert_eq!(table.len(), 20_000);
    print("scan-names", (peak, held));
    let text = names.join(" ");
    let (peak, held, (matcher, hits)) = measure(|| {
        let matcher = Matcher::new(table.clone(), b"n0123456789");
        let hits = matcher.find(text.as_bytes(), u32::MAX).expect("the hits");
        (matcher, hits)
    });
    assert_eq!((matcher.names().len(), hits.len()), (20_000, 20_000));
    print("scan-matcher", (peak, held));
    drop((text, context));

    let scores: Vec<Rational> = (0..100_000)
        .map(|i| Rational::new(i % 97, 7).expect("a score"))
        .collect();
    let claims: Vec<Rational> = (0..10_000).map(|i| Rational::integer(1 + i % 89)).collect();
    let rule = Rule::new(None, None, Rational::ONE).expect("the rule");
    let (peak, held, (decision, shares)) = measure(|| {
        let decision = decide(&scores, &rule).expect("the decision");
        let released = [Method::Hamilton, Method::Jefferson, Method::Webster];
        let shares = released.map(|m| apportion(&claims, 100_000, m).expect("the shares"));
        (decision, shares)
    });
    assert_eq!((decision.tied().len(), shares[2].seats()), (8241, 100_000));
    print("pick", (peak, held));

    let tokens = tally_tokens(64);
    let pairs = |n: usize| {
        measure(|| {
            let mut fold = PairFold::new(5, 8192).expect("the fold");
            for chunk in tokens[..n].chunks(1000) {
                fold.push(chunk).expect("the tokens pushed");
            }
            fold
        })
    };
    let (short, _, part) = pairs(10_000);
    assert_eq!(part.tokens(), 10_000);
    drop(part);
    let (peak, held, fold) = pairs(100_000);
    assert_eq!(fold.tokens(), 100_000);
    assert!(fold.entries() <= 64 + 64 * 64 && peak * 2 <= short * 3);
    print("tally-pairs", (peak, held));
    drop((tokens, fold));

    let tokens = tally_tokens(1000);
    let heavy = |n: usize| {
        measure(|| {
            let mut fold = HeavyFold::new(64).expect("the fold");
            for chunk in tokens[..n].chunks(1000) {
                fold.push(chunk).expect("the tokens pushed");
            }
            fold
        })
    };
    let (short, _, part) = heavy(10_000);
    assert_eq!(part.seen(), 10_000);
    drop(part);
    let (peak, held, fold) = heavy(100_000);
    assert_eq!(fold.seen(), 100_000);
    assert!(fold.items().len() <= 64 && peak * 2 <= short * 3);
    print("tally-heavy", (peak, held));

    for limbs in [64_u32, 4096] {
        let one = WideInteger::new(1, limbs).expect("one");
        let unit = WideRational::integer(&one);
        let limb = WideInteger::new((1 << 64) - 59, limbs).expect("a number of one limb");
        let mut root = WideRational::new(&one, &limb).expect("the fraction");
        while root.denominator().limbs() < limbs / 2 {
            root = root.checked_mul(&root).expect("the square");
        }
        let half = root.denominator().clone();
        let (peak, held, (whole, sum)) = measure(|| {
            let whole = half.checked_mul(&half).expect("the product");
            let division = whole.div_rem(&half).expect("the division");
            assert!(division.quotient == half && division.remainder.signum() == 0);
            assert!(whole.gcd(&half).expect("the divisor") == half);
            let small = root.checked_mul(&root).expect("the small fraction");
            assert!(*small.denominator() == whole);
            let rest = unit.checked_sub(&small).expect("the rest");
            let sum = rest.checked_add(&small).expect("the sum");
            (whole, sum)
        });
        assert!(whole.limbs() == limbs && sum == unit);
        // The bound the sizes in the code give for a budget of L limbs. When the last sum runs
        // the case holds 5 L limbs of its own: the product, the quotient with the list its
        // remainder was cut from, and the two fractions. The sum holds 14 L: its two working
        // parts of 2 L, the two copies Euclid's steps divide, the two scaled copies the division
        // makes, and its remainder. 16 limbs cover the ones over.
        let bound = 8 * (19 * limbs as usize + 16);
        assert!(peak <= bound, "the peak {peak} is past the bound {bound}");
        print(&format!("wide-{limbs}"), (peak, held));
    }

    let splitter =
        std::fs::read_to_string(tests.join("lex-splitter.txt")).expect("a text of tests/");
    let splitter = Splitter::read(&splitter).expect("the splitter");
    let text = "Ab cd ef gh ij. ".repeat(65_536);
    // The words alone: what stays is 12 bytes a piece, and the peak is at most 24 a piece and the
    // splitter's text read once.
    let (peak, held, found) = measure(|| words(&splitter, &text).expect("the words"));
    assert_eq!((text.len(), found.count()), (1 << 20, 655_360));
    assert_eq!(held, 12 * found.count());
    assert!(peak <= 24 * found.count() + 4096, "{peak}");
    drop(found);
    let (peak, held, (found, parted)) = measure(|| {
        let found = words(&splitter, &text).expect("the words");
        let parted = sentences(&splitter, &text).expect("the sentences");
        (found, parted)
    });
    assert_eq!((found.count(), parted.count()), (655_360, 131_072));
    assert_eq!(held, 12 * (found.count() + parted.count()));
    print("token", (peak, held));

    let text = {
        let mut text: String = (0..50).map(|j| format!("real x{j}\n")).collect();
        for i in 0..2_000_usize {
            let x = |m: usize| (i * m + m) % 50;
            let k = i % 9;
            text.push_str(&format!(
                "c{i}: not (x{} <= {k} and x{} > {k}) or (x{} = {k} implies x{} != {k}) or not x{} + x{} < {k}\n",
                x(7), x(11), x(13), x(17), x(19), x(23)
            ));
        }
        text
    };
    let (peak, held, (claims, found)) = measure(|| {
        let claims = logic::parse(&text).expect("the claims read");
        assert_eq!(claims.digest().len(), 64);
        let found = logic::clauses(&claims).expect("their normal form");
        (claims, found)
    });
    assert_eq!((claims.claims().len(), found.tops.len()), (2_000, 2_000));
    let bound = claims_bound(&text, &claims, &found);
    assert!(peak <= bound, "the peak {peak} is past the bound {bound}");
    print("claims", (peak, held));
    drop((claims, found));
    // The bound holds over other shapes too: one wide join, one long sum, many equalities.
    for text in [
        format!("statement p\nc: {}p\n", "p and ".repeat(5_000)),
        format!("real x\nc: {}x <= 1\n", "x + ".repeat(5_000)),
        (0..300)
            .map(|j| format!("real x{j}\n"))
            .chain((0..300).map(|j| format!("c{j}: 2 x{j} = {j}\n")))
            .collect(),
        (0..40)
            .map(|j| format!("statement p{j}\n"))
            .chain((0..400).map(|j| format!("c{j}: not (p{} iff not p{})\n", j % 40, j * 7 % 40)))
            .collect(),
    ] {
        let (peak, _, (claims, found)) = measure(|| {
            let claims = logic::parse(&text).expect("the claims read");
            let found = logic::clauses(&claims).expect("their normal form");
            (claims, found)
        });
        let bound = claims_bound(&text, &claims, &found);
        assert!(peak <= bound, "the peak {peak} is past the bound {bound}");
    }

    let chain: Vec<(Vec<u32>, u32)> = std::iter::once((vec![], 0))
        .chain((1..65_536u32).map(|i| (vec![i - 1], i)))
        .collect();
    let (peak, held, (rules, closure)) = measure(|| {
        let rules = HornRules::new(65_536, &chain).expect("the rules");
        let closure = horn_closure(&rules);
        (rules, closure)
    });
    assert_eq!((rules.len(), closure.count()), (65_536, 65_536));
    print("horn", (peak, held));
    drop((context, text));

    let (peak, held, (table, mean)) = measure(|| {
        let mut table = Confusion::new(MAX_CLASSES).expect("the table");
        for i in 0..100_000_usize {
            table
                .add(i * 7919 % MAX_CLASSES, i % MAX_CLASSES)
                .expect("an item counted");
        }
        let mean = table.mean_f1().expect("the mean");
        (table, mean)
    });
    assert_eq!((table.items(), mean.classes()), (100_000, 1024));
    print("score-confusion", (peak, held));

    let ring: Vec<(usize, usize, u64)> = (0..100_000_usize)
        .map(|v| (v, (v + 1) % 100_000, 1))
        .collect();
    let ring = Rows::from_counts(100_000, &ring).expect("the ring");
    let (peak, held, parts) = measure(|| components(&ring));
    assert_eq!((parts.nodes(), parts.count()), (100_000, 1));
    // The design's figures: twelve bytes a node held, and at most 48 a node while it works, a
    // machine word being eight bytes here.
    assert!(held == 12 * parts.nodes() && peak <= 48 * parts.nodes());
    print("components", (peak, held));

    let values = (0..100_000_i128)
        .map(|i| Rational::new(i, 3).expect("a third"))
        .collect::<Vec<_>>();
    let alpha = Rational::new(1, 20).expect("a twentieth");
    let p = Rational::new(3, 4).expect("three quarters");
    let (limits_peak, limits_held, limits) =
        measure(|| proportion(150, 300, &alpha, 16, 128).expect("the limits"));
    let (peak, held, at) = measure(|| quantile(&values, &p, 8).expect("the quantile"));
    assert_eq!(
        (limits.bits, at.value),
        (16, Rational::new(899_995, 36).expect("the value"))
    );
    // The bounds the design states for this module: 8 (14 L + 8) bytes for the limits under a
    // budget of L limbs, here 128, and 2 KiB for the quantile, whose values are of eight limbs.
    assert!(
        limits_peak <= 8 * (14 * 128 + 8),
        "the limits' peak {limits_peak} is past its bound"
    );
    assert!(peak <= 2048, "the quantile's peak {peak} is past its bound");
    print("sample", (peak.max(limits_peak), held + limits_held));
    drop((names, table, matcher, hits));

    let words: Vec<String> = (0..1_000).map(|i| format!("n{i}")).collect();
    let words = Names::new(&words, MAX_NODES).expect("the table of the statements");
    let said = |i: u32, source: u32, denied: bool| {
        let value = Value::Whole(i128::from(i % 10));
        Fact::new(i / 100, i / 10 % 10, value, denied, source, Rational::ONE).expect("a statement")
    };
    let (peak, held, first) = measure(|| {
        let mut store = Store::new(&words, &[1], MAX_FACTS).expect("the store");
        for i in 0..100_000 {
            assert!(store.insert(said(i, 0, false)).expect("a statement put in"));
        }
        store
    });
    assert_eq!(first.len(), 100_000);
    print("fact-store", (peak, held));
    let mut second = Store::new(&words, &[1], MAX_FACTS).expect("the second store");
    for i in 0..100_000 {
        assert!(second
            .insert(said(i, 1, i % 2 == 1))
            .expect("a statement put in"));
    }
    let (peak, held, (joined, counts, page)) = measure(|| {
        let joined = merge(&first, &second).expect("the stores joined");
        let counts = [Found::Agrees, Found::Denied, Found::TwoValues].map(|f| joined.count(f));
        let page = joined
            .findings(Found::TwoValues, 0, MAX_PAGE)
            .expect("a page of findings");
        (joined, counts, page)
    });
    assert_eq!(
        (joined.len(), counts, page.len()),
        (200_000, [50_000, 50_000, 100_000], 65_536)
    );
    print("fact-merge", (peak, held));
    drop(written);

    let documents: Vec<Vec<usize>> = (0..1_000_usize)
        .map(|j| (0..100).map(|i| (j * 7919 + i * 104_729) % 997).collect())
        .collect();
    let mut collection = Collection::new();
    for d in &documents {
        collection.add(d).expect("a document");
    }
    let query = [1, 17, 300, 512, 996];
    let wide = Rule::new(None, None, Rational::integer(1 << 40)).expect("a rule");
    let (peak, held, found) =
        measure(|| best_match(&collection, &query, &documents, k1, b, 16, &wide).expect("a match"));
    let tied = found.decision().tied().len();
    assert_eq!(tied, documents.len());
    // The design's formula: 32 bytes a document while it decides, 96 a distinct query term, 32 a
    // tied document and 32 a carried pair.
    let pairs: usize = found.carried().iter().map(Vec::len).sum();
    assert!(peak <= 32 * documents.len() + 96 * query.len() + 32 * tied + 32 * pairs + 512);
    print("match", (peak, held));
    // The same formula at the most distinct query terms, one document holding them all, at no
    // binary places, where every part is 0 and nothing is carried.
    let long: Vec<usize> = (0..1 << 16).collect();
    let (peak, _, found) =
        measure(|| best_match(&collection, &long, &[&long], k1, b, 0, &wide).expect("a match"));
    assert_eq!(found.carried(), &[vec![]]);
    assert!(peak <= 32 + 96 * long.len() + 32 + 512);

    let classes = 1_usize << 16;
    let mut fold = NaiveBayesFold::new(16, classes).expect("a fold");
    for c in 0..classes {
        fold.add(&[c % 16], c).expect("a document");
    }
    let document: Vec<usize> = (0..16).collect();
    let odds = Rational::integer(3);
    let (peak, held, prefix) =
        measure(|| bayes_prefix(&fold, &document, &odds, 16).expect("a prefix"));
    // The design's formula: 16 bytes a class for the running scores and 16 for the weight of an
    // unseen term, beyond the fold and the document; the checker 16 a class.
    assert!(peak <= 32 * classes + 512);
    print("bayes-prefix", (peak, held));
    let (peak, _, reasons) =
        measure(|| verify_bayes_prefix(&fold, &document, &prefix).expect("a check"));
    assert!(reasons.is_empty());
    assert!(peak <= 16 * classes + 512);

    // The design's formula for an automaton: 64 bytes a node of the states' patterns together and
    // of the one derivative in flight, 4 a cell of the table, 2 a state, 4 a letter, and 4 KiB;
    // once built it keeps the table, the marks, the cuts and the pattern.
    let bound = |states: usize, letters: usize, nodes: usize, flight: usize| {
        64 * (nodes + flight) + 4 * states * letters + 2 * states + 4 * letters + 4096
    };
    let kept = |states: usize, letters: usize, pattern: &Pattern| {
        4 * states * letters + 2 * states + 4 * letters + 64 * pattern.nodes() + 4096
    };
    let ab = Pattern::symbols(&[(97, 98)]).expect("a class");
    let mut parts = vec![
        ab.star().expect("a star"),
        Pattern::symbols(&[(97, 97)]).expect("a class"),
    ];
    parts.extend(std::iter::repeat_n(ab, 10));
    let growth = Pattern::seq(&parts).expect("the pattern");
    let (peak, held, machine) =
        measure(|| Automaton::compile(&growth, MAX_STATES).expect("the automaton"));
    let (states, letters) = (machine.states() as usize, machine.cuts().len());
    assert_eq!((states, letters), (2049, 4));
    // The states' patterns hold 97,280 nodes together, the largest 80.
    assert!(peak <= bound(states, letters, 97_280, 80 * 80));
    assert!(held <= kept(states, letters, &growth));
    print("pattern-growth", (peak, held));
    drop(machine);
    let ranges: Vec<(u32, u32)> = (0..512).map(|i| (2 * i, 2 * i)).collect();
    let class = Pattern::symbols(&ranges).expect("the class");
    let mut parts = vec![class.star().expect("a star")];
    parts.extend(std::iter::repeat_n(class, 15));
    let shared = Pattern::seq(&parts).expect("the pattern");
    let (peak, held, machine) = measure(|| Automaton::compile(&shared, 17).expect("the automaton"));
    let (states, letters) = (machine.states() as usize, machine.cuts().len());
    assert_eq!((states, letters), (17, 1024));
    // 1,542 nodes together, the largest 138; copied, the states' ranges alone would be 5,636,096
    // bytes.
    assert!(peak <= bound(states, letters, 1_542, 138 * 138));
    assert!(peak < 5_636_096);
    assert!(held <= kept(states, letters, &shared));
    print("pattern-shared", (peak, held));
    drop((collection, documents));

    let claim = vec![b'c'; 1 << 20];
    let reasons: Vec<String> = (0..16).map(|i| format!("{i:064}")).collect();
    let (peak, held, record) = measure(|| {
        let c = Claim::new(&claim, b"", "a checker", Verdict::Refused, reasons).expect("a claim");
        let bytes = c.bytes();
        (c, bytes)
    });
    // The design's formulas: the value keeps the checker's name and the reasons it is given, 24
    // bytes a reason and 512 more; its bytes at most 6 T + 96 f + 4,096 beside it, for T bytes of
    // f fields. The claim's own bytes are hashed where they lie.
    let (t, f) = (record.1.len(), 10 + 16);
    assert!(peak <= 9 + 16 * 64 + 24 * 16 + 512 + 6 * t + 96 * f + 4096);
    print("claim-record", (peak, held));
    drop((record, claim));

    let mut rulings = Vec::with_capacity(8192);
    for key in ["rate", "other"] {
        let mut before = ZERO.to_string();
        for i in 0..4096 {
            let r = Ruling::new(key, &before, &i.to_string()).expect("a ruling");
            before = r.id();
            rulings.push(r);
        }
    }
    rulings.reverse();
    let (peak, held, answer) = measure(|| in_force(&rulings, "rate").expect("an answer"));
    assert_eq!(answer.ids().len(), 4096);
    let longest = rulings.iter().map(|r| r.bytes().len()).max().unwrap_or(0);
    // 160 bytes a ruling of the key, 6 times the longest ruling's bytes and 4,096 more.
    assert!(peak <= 160 * 4096 + 6 * longest + 4096);
    print("in-force", (peak, held));
    let (peak, _, reasons) =
        measure(|| verify_in_force(&rulings, "rate", &answer).expect("a check"));
    assert!(reasons.is_empty());
    assert!(peak <= 160 * 4096 + 6 * longest + 4096);
    drop((answer, rulings));

    let differ: Vec<Vec<u8>> = (0..4096_u32).map(|i| i.to_be_bytes().to_vec()).collect();
    let calls: Vec<Vec<u8>> = (0..65_536_u32)
        .map(|i| {
            (i.wrapping_mul(2_654_435_761) % 8192)
                .to_be_bytes()
                .to_vec()
        })
        .collect();
    let (peak, held, counted) = measure(|| exposure(&calls, &differ).expect("an exposure"));
    // 16 bytes a differing argument and 512 more.
    assert!(peak <= 16 * differ.len() + 512);
    print("exposure", (peak, held));
    let (peak, _, reasons) =
        measure(|| verify_exposure(&calls, &differ, &counted).expect("a recount"));
    assert!(reasons.is_empty());
    assert!(peak <= 16 * differ.len() + 512);
    // The most calls times differing arguments that may be read, 2^30, counted and recounted.
    let differ: Vec<Vec<u8>> = (0..32_768_u32).map(|i| i.to_be_bytes().to_vec()).collect();
    let calls: Vec<Vec<u8>> = differ.iter().rev().cloned().collect();
    let most = exposure(&calls, &differ).expect("the most");
    assert_eq!((most.exposed(), most.met()), (32_768, 32_768));
    assert!(verify_exposure(&calls, &differ, &most)
        .expect("a recount")
        .is_empty());
    drop((calls, differ, most));

    // The design's formula: 16 bytes a category for the fold (its counts and one row of scratch),
    // 8 a category for the value, whatever the number of items.
    let k = 1 << 16;
    let (peak, held, value) = measure(|| {
        let mut fold = ManyCodersFold::new(k, 3).expect("a fold");
        for i in 0..100_000 {
            fold.add_labels(&[i % k, 7 * i % k, 13 * i % k])
                .expect("an item");
        }
        fold.result().expect("the value")
    });
    assert_eq!((value.items(), value.counts().len()), (100_000, k));
    assert!(peak <= 16 * k + 64 + 8 * k + 160 + 512);
    print("many-coders", (peak, held));
    // The checker holds its own counts of the categories, 16 bytes each, and reads the table once.
    let table: Vec<Vec<u64>> = (0..1_000_u64)
        .map(|i| {
            (0..1_024_u64)
                .map(|c| u64::from(c == i % 1_024) * 3)
                .collect()
        })
        .collect();
    let value = fastwsp::measure::stat::many_coders(&table, 3).expect("the value");
    let (peak, _, reasons) = measure(|| verify_many_coders(&table, 3, &value).expect("reasons"));
    assert!(reasons.is_empty());
    assert!(peak <= 16 * 1_024 + 512);
    drop((table, value));

    // The design's formula: 8 bytes a unit for the one arrangement it judges, and 16 a block (the
    // blocks of the arrangements and the value's own); the data are hashed as they are written.
    let n = 1 << 16;
    let values: Vec<Rational> = (0..n).map(|i| Rational::integer(i as i128 % 7)).collect();
    let weights: Vec<Rational> = (0..n)
        .map(|i| Rational::integer(if i % 2 == 0 { 1 } else { -1 }))
        .collect();
    let blocks = vec![2; n / 2];
    let bound = 8 * n + 16 * blocks.len() + 512;
    let (peak, held, test) = measure(|| {
        block_test(
            &values,
            &weights,
            &blocks,
            Tail::Both,
            100,
            Seed(1),
            "memory",
        )
        .expect("a test")
    });
    assert_eq!((test.arrangements(), test.exact()), (100, false));
    assert!(peak <= bound && peak <= 184 * n + 608);
    print("block-test", (peak, held));
    let (peak, _, reasons) =
        measure(|| verify_block_test(&values, &weights, &test).expect("reasons"));
    assert!(reasons.is_empty());
    assert!(peak <= bound && peak <= 184 * n + 608);
    drop(machine);

    let associations = |n: u64| {
        measure(|| {
            let mut before = association_drawn(0);
            let mut greater = 0_u64;
            for i in 1..n {
                let v = association_drawn(i);
                let ends = (v.information(), v.adjusted());
                black_box((
                    ends.0.expect("the ends"),
                    ends.1.expect("the ends"),
                    v.bytes(),
                ));
                greater += u64::from(order(&v, &before) == std::cmp::Ordering::Greater);
                before = v;
            }
            greater
        })
    };
    let (short, _, _) = associations(10_000);
    let (peak, held, greater) = associations(100_000);
    assert!(greater > 0 && peak == short && held == 0);
    assert!(peak <= 1024);
    print("tally-association", (peak, held));

    drop((values, weights, blocks, test));

    // The design's bound: a meeting and its check hold nothing that grows with the rows.
    let space = Space::new(None, None, Family::Unhashed, 1 << 20, Coding::Counts).expect("a space");
    let a: Vec<(u64, i64)> = (0..100_000).map(|k| (2 * k, k as i64 - 50_000)).collect();
    let b: Vec<(u64, i64)> = (0..100_000).map(|k| (3 * k, 1)).collect();
    let (peak, held, met) = measure(|| meet(&space, &a, &space, &b).expect("a meeting"));
    assert_eq!(met.shared(), 33_334);
    assert!(peak <= 1_024);
    print("meeting", (peak, held));
    let (peak, _, reasons) =
        measure(|| verify_meeting(&space, &a, &space, &b, &met).expect("reasons"));
    assert!(reasons.is_empty());
    assert!(peak <= 4_096);

    // The draw reads the weights three times and holds nothing that grows with them.
    let ones = vec![Rational::ONE; MAX_CHOICES];
    let stream = Seed(7).stream("choice");
    let (peak, held, choice) =
        measure(|| choose(&ones, Scale::Plain, &stream, 0, 64).expect("a draw"));
    assert_eq!((choice.index(), choice.draws(), held), (866_739, 1, 0));
    assert!(peak <= 256);
    let (check, _, reasons) = measure(|| verify_choice(&ones, &stream, &choice).expect("reasons"));
    assert!(reasons.is_empty() && check <= 256);
    print("seed-choice", (peak.max(check), held));

    // The design's bound for a pairing: beyond the input and the answer, 12 bytes a pair of it, at
    // most 4 p + 24 l + 4 r + 4 bytes; its check 4 l + (l + r) / 4 + 64 and its reasons.
    let (l, r) = (4_096usize, 4_096usize);
    let pairs: Vec<(u32, u32)> = (0..l as u32)
        .flat_map(|a| (0..16u32).map(move |t| (a, (17 * a + 257 * t) % 4_096)))
        .collect();
    let (peak, held, m) = measure(|| matching(l, r, &pairs).expect("a pairing"));
    assert_eq!((m.size(), pairs.len()), (4_096, 65_536));
    assert!(peak <= 4 * pairs.len() + 24 * l + 4 * r + 4 + 12 * m.size());
    print("pairing", (peak, held));
    let (peak, _, reasons) = measure(|| verify_matching(l, r, &pairs, &m).expect("reasons"));
    assert!(reasons.is_empty());
    assert!(peak <= 4 * l + (l + r) / 4 + 64);

    // The design's bound for a cheapest assignment with a cell forbidden: 12 bytes an allowed
    // cell, the pairing's own 28 n + 4, and 256 n + 512, beyond the input and the answer's 40 n;
    // its check 8 n + n / 2 + 64 and its reasons.
    let n = 128usize;
    let costs: Vec<Option<i128>> = (0..n * n)
        .map(|k| (k != 0).then(|| ((7 * (k / n) * (k % n) + k / n + 3 * (k % n)) % 101) as i128))
        .collect();
    let (peak, held, answer) = measure(|| cheapest(n, &costs).expect("an assignment"));
    let Cheapest::Found(a) = &answer else {
        panic!("the table seats every row")
    };
    assert_eq!(a.side(), n);
    assert!(peak <= 12 * (n * n - 1) + 28 * n + 4 + 256 * n + 512 + 40 * n);
    print("cheapest", (peak, held));
    let (peak, _, reasons) = measure(|| verify_cheapest(n, &costs, &answer).expect("reasons"));
    assert!(reasons.is_empty());
    assert!(peak <= 8 * n + n / 2 + 64);

    // With no cell forbidden: at most 256 n + 512 bytes beyond the input and the answer.
    let open: Vec<Option<i128>> = costs.iter().map(|c| c.or(Some(5))).collect();
    let (peak, held, answer) = measure(|| cheapest(n, &open).expect("an assignment"));
    assert!(matches!(&answer, Cheapest::Found(a) if a.side() == n));
    assert!(peak <= 256 * n + 512 + held, "{peak} {held}");
    eprintln!("cheapest, no cell forbidden, side {n}: peak {peak}, held {held}");

    // The check of an answer that is not the only one, at the largest side: 8 n + n / 2 + 64.
    let n = 1_024usize;
    let zeros = vec![Some(0i128); n * n];
    let second = (0..n as u32).map(|i| (i + 1) % n as u32).collect();
    let rows = (0..n as u32).collect();
    let a = Assignment::new(rows, 0, vec![0; n], vec![0; n], Only::No { second }).expect("a value");
    let answer = Cheapest::Found(a);
    let (peak, _, reasons) = measure(|| verify_cheapest(n, &zeros, &answer).expect("reasons"));
    assert!(reasons.is_empty());
    assert!(peak <= 8 * n + n / 2 + 64, "{peak}");
    eprintln!("verify_cheapest of a second, side {n}: peak {peak}");
    drop(ones);

    // A listing holds its sets and a few more; a base its rules and a few sets more (LLD §6.65).
    let set = |n: usize, m: &[usize]| Bits::from_members(n, m).expect("a set");
    let lacking: Vec<Bits> = (0..12)
        .map(|g| set(12, &(0..12).filter(|&a| a != g).collect::<Vec<_>>()))
        .collect();
    let table = Context::new(12, lacking).expect("a table");
    let (peak, held, listing) = measure(|| concepts(&table, None, 1 << 16).expect("a listing"));
    assert_eq!(listing.len(), 4_096);
    // (k + 4)(8w + 32) + 64 at k = 4,096 and w = 1, and half the sets' places again while the
    // list grows.
    assert!(peak <= 4_100 * 40 + 64 + 2_048 * 32, "{peak}");
    let (check, _, reasons) = measure(|| verify_listing(&table, &listing).expect("reasons"));
    assert!(reasons.is_empty() && check <= 4 * 40 + 1_024, "{check}");
    let alone: Vec<Bits> = (0..64).map(|g| set(64, &[g])).collect();
    let diagonal = Context::new(64, alone).expect("a table");
    let whole = concepts(&diagonal, None, 1 << 16).expect("a listing");
    let (base_peak, base_held, base) =
        measure(|| implications(&diagonal, u32::MAX).expect("a base"));
    assert_eq!(base.len(), 2_016);
    // (2r + 5)(8w + 32) + 64 at r = 2,016 and w = 1, and half the rules' places again while the
    // list grows.
    assert!(base_peak <= 4_037 * 40 + 64 + 1_024 * 48, "{base_peak}");
    let (base_check, _, reasons) =
        measure(|| verify_basis(&diagonal, &whole, &base).expect("reasons"));
    assert!(
        reasons.is_empty() && base_check <= 6 * 40 + 1_024,
        "{base_check}"
    );
    print(
        "concept",
        (
            peak.max(check).max(base_peak).max(base_check),
            held.max(base_held),
        ),
    );

    // The design's bounds for shared runs and an overlap: 24 bytes a run, and 8 bytes a window of
    // the two sequences, beyond the inputs; each value is freed before the next is made.
    let first: Vec<String> = (0..1_000_usize).map(|i| format!("t{}", i % 97)).collect();
    let second: Vec<String> = (0..1_000_usize).map(|i| format!("t{}", i % 89)).collect();
    let (runs_peak, runs_held, runs) =
        measure(|| common_runs(&first, &second, 1, u64::MAX).expect("the runs"));
    assert_eq!((runs.count(), runs.longest()), (132, 89));
    assert_eq!(runs.window_pairs(2), Ok(10_219));
    assert!(runs_peak <= 24 * runs.count() as usize, "{runs_peak}");
    drop(runs);
    let (peak, held, counts) = measure(|| {
        let o = overlap(&first, &second, 2, u64::MAX).expect("the overlap");
        (
            o.first_distinct(),
            o.second_distinct(),
            o.shared(),
            o.pairs(),
        )
    });
    assert_eq!(counts, (97, 89, 88, 10_219));
    assert!(peak <= 8 * (999 + 999), "{peak}");
    print("align-runs", (runs_peak.max(peak), runs_held.max(held)));

    let n = 100_000_usize;
    let ring: Vec<(usize, usize, u64)> = (0..n).map(|v| (v, (v + 1) % n, 1)).collect();
    let ring = Rows::from_counts(n, &ring).expect("the ring");
    let (peak, held, parts) = measure(|| strong_components(&ring));
    assert_eq!(
        (parts.nodes(), parts.count(), parts.cycle().len()),
        (n, 1, n)
    );
    // The design's figures: 20 bytes a node and 4 a node of the cycle held, and at most
    // `4 m + 24 n + 8` while it works, the ring having as many edges as nodes.
    assert!(held == 24 * n && peak <= 28 * n + 8, "{peak} {held}");
    let (check, _, ()) = measure(|| strong_check(&ring, &parts).expect("the check"));
    // A root for each part and a mark for each node, in words of 64: `4 count + 8 ceil(n / 64)`.
    assert!(check <= 4 + n.div_ceil(64) * 8, "{check}");
    print("strong", (peak.max(check), held));

    // The design's bound for pairs in order: one entry a distinct score, at most 128 bytes each,
    // and nothing that grows with the items; the pairs are counted in no more.
    let (peak, held, (fold, pairs)) = measure(|| {
        let mut fold = PairsFold::new();
        for i in 0..200_000_usize {
            let score = Rational::new((i * 7919 % MAX_SCORES) as i128, 7).expect("a score");
            let added = if i % 2 == 0 {
                fold.add_high(&score)
            } else {
                fold.add_low(&score)
            };
            added.expect("an item counted");
        }
        let pairs = fold.result().expect("the pairs");
        (fold, pairs)
    });
    assert_eq!(
        (fold.scores(), pairs.high(), pairs.low()),
        (MAX_SCORES, 100_000, 100_000)
    );
    assert!(peak <= 128 * MAX_SCORES, "{peak}");
    print("score-pairs", (peak, held));

    // The design's bounds for a number of L limbs and for a fraction of parts of P and Q limbs:
    // the root at most 8 (4 L + 8) bytes, the nearest float 8 (3 (P + Q) + 40), its check
    // 8 (2 (P + Q) + 60).
    let limbs = 4096_usize;
    let one = WideInteger::new(1, 4096).expect("one");
    let top = {
        let mut bytes = format!("{:<23}\n", "wide integer + 4096").into_bytes();
        bytes.extend(std::iter::repeat_n(0xff, 8 * limbs));
        WideInteger::read(&bytes, 4096).expect("2^262,144 − 1")
    };
    let (peak, held, root) = measure(|| top.sqrt_rem().expect("the root"));
    assert_eq!((root.root.limbs(), root.remainder.limbs()), (2048, 2049));
    let (check, _, passed) = measure(|| check_root(&top, &root).expect("the check"));
    assert!(passed);
    let bound = 8 * (4 * limbs + 8);
    assert!(peak <= bound && check <= bound, "{peak} {check} {bound}");
    print("wide-sqrt-4096", (peak.max(check), held));
    drop(root);

    let below = top
        .checked_sub(&one)
        .and_then(|x| x.checked_sub(&one))
        .expect("2^262,144 − 3");
    let near = WideRational::new(&top, &below).expect("the fraction");
    let (peak, held, float) = measure(|| near.nearest_f64().expect("the float"));
    assert_eq!(float.to_bits(), 0x3ff0_0000_0000_0000);
    let (check, _, passed) = measure(|| check_nearest(&near, float).expect("the check"));
    assert!(passed);
    let parts = 2 * limbs;
    assert!(peak <= 8 * (3 * parts + 40), "{peak}");
    assert!(check <= 8 * (2 * parts + 60), "{check}");
    print("wide-nearest-4096", (peak.max(check), held));

    // The design's bounds, w = 8 B + 40 bytes a whole number: eliminate at most
    // w (m n + m + 2 (r² + 2 r n) + 10) + 4,096 bytes, solve w (m (n + m + 1) + m + 2 max(m, n) + 10)
    // + 4,096, and each checker 6 (8 · 8,192 + 40).
    let checker = 6 * (8 * 8192 + 40);
    for (name, m, n, budget, entries) in [
        ("wide-matrix-64", 64, 64, 64, matrix_64()),
        ("wide-matrix-cap", 2, 4, 1024, matrix_cap()),
    ] {
        let a = Matrix::new(m, n, entries, budget).expect("the matrix");
        let b: Vec<WideRational> = (1..=m as u64)
            .map(|i| WideRational::integer(&WideInteger::new(i as i128, budget).expect("b")))
            .collect();
        let (peak, held, e) = measure(|| eliminate(&a, Pivot::First).expect("the elimination"));
        assert_eq!(e.rank(), m);
        let (solving, _, x) = measure(|| solve(&a, &b, Pivot::First).expect("the solution"));
        assert!(x.is_solved());
        let (check, _, reasons) = measure(|| verify_elimination(&a, &e).expect("the check"));
        assert!(reasons.is_empty(), "{reasons:?}");
        let (checking, _, reasons) = measure(|| verify_solution(&a, &b, &x).expect("the check"));
        assert!(reasons.is_empty(), "{reasons:?}");
        let (w, r) = (8 * budget as usize + 40, e.rank());
        assert!(
            peak <= w * (m * n + m + 2 * (r * r + 2 * r * n) + 10) + 4096,
            "{name} {peak}"
        );
        assert!(
            solving <= w * (m * (n + m + 1) + m + 2 * m.max(n) + 10) + 4096,
            "{name} {solving}"
        );
        assert!(check.max(checking) <= checker, "{name} {check} {checking}");
        print(name, (peak.max(solving).max(check).max(checking), held));
    }

    // The design's bound for one evaluation, with w = places + guard and v = w + ceil(1443 |x| /
    // 1000) + 2 the bits of the largest bound held: at most 96 (ceil(2 v / 64) + 1) + 4,096 bytes,
    // 236,512 at the heaviest; its check the same, and a decision one evaluation at a time.
    let x = Rational::integer(MAX_EXP_ARGUMENT);
    let (peak, held, e) = measure(|| exp_fixed(&x, MAX_EXP_PLACES).expect("the enclosure"));
    assert_eq!((e.halvings(), e.guard(), e.terms()), (13, 5969, 5916));
    let (check, _, reasons) = measure(|| verify_exp_fixed(&x, &e).expect("the check"));
    assert!(reasons.is_empty(), "{reasons:?}");
    let v = MAX_EXP_PLACES as usize + 5969 + 5911 + 2;
    let bound = 96 * ((2 * v).div_ceil(64) + 1) + 4096;
    let y = Rational::new(1, 3 << 24).expect("x");
    let q = Rational::new(
        154_019_550_987_823_383_580_677_224_005_633,
        154_019_547_927_729_872_281_849_439_453_184,
    )
    .expect("q");
    let end = BudgetEnd::Refuse;
    let (deciding, _, d) = measure(|| exp_below(&y, &q, MAX_EXP_EVALUATIONS, end).expect("d"));
    assert_eq!((d.verdict(), d.evaluations()), (ExpVerdict::AtLeast, 3));
    assert!(
        peak.max(check).max(deciding) <= bound,
        "{peak} {check} {deciding} {bound}"
    );
    print("num-exp", (peak.max(check).max(deciding), held));

    let claims: Vec<Rational> = (0..10_000)
        .map(|i| Rational::integer((1_i128 << 64) + i % 89))
        .collect();
    let divisors = [Method::Adams, Method::Dean, Method::Huntington];
    // The bound apportion's text gives, 96 n + 8 t + 256 bytes, with no claim tied, held by each
    // method on its own, Huntington's products passing 128 bits: on these claims, and on the two
    // claims 2^100 − 1 and 1, where every comparison of Huntington's takes them.
    let two = [Rational::integer((1 << 100) - 1), Rational::ONE];
    for m in divisors {
        let (peak, _, s) = measure(|| apportion(&claims, 100_000, m).expect("the shares"));
        assert!(
            s.only().is_some() && peak <= 96 * claims.len() + 256,
            "{m:?} {peak}"
        );
        let (peak, _, s) = measure(|| apportion(&two, 1 << 20, m).expect("the shares"));
        assert!(
            s.only().is_some() && peak <= 96 * two.len() + 256,
            "{m:?} {peak}"
        );
    }
    let (peak, held, shares) =
        measure(|| divisors.map(|m| apportion(&claims, 100_000, m).expect("the shares")));
    assert!(shares.iter().all(|s| s.seats() == 100_000));
    print("pick-divisors", (peak, held));
}

/// The next of the sequence s ← 6364136223846793005 s + 1442695040888963407 mod 2^64 that both
/// matrices of the memory case read, from s = 1.
fn step(s: &mut u64) -> u64 {
    *s = s
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    *s
}

/// The 64 × 64 matrix of the memory case: each entry the top 20 bits of the next of the sequence,
/// below 2^20.
fn matrix_64() -> Vec<WideRational> {
    let mut s = 1_u64;
    (0..64 * 64)
        .map(|_| {
            let v = step(&mut s) >> 44;
            WideRational::integer(&WideInteger::new(i128::from(v), 64).expect("an entry"))
        })
        .collect()
}

/// The 2 × 4 matrix of the memory case: each entry a whole number of 500 limbs, the next 500 of
/// the sequence, least significant first, the top limb's high bit set.
fn matrix_cap() -> Vec<WideRational> {
    let mut s = 1_u64;
    (0..2 * 4)
        .map(|_| {
            let mut bytes = format!("{:<23}\n", "wide integer + 500").into_bytes();
            for k in 0..500 {
                let limb = step(&mut s);
                let limb = if k == 499 { limb | 1 << 63 } else { limb };
                bytes.extend_from_slice(&limb.to_le_bytes());
            }
            WideRational::integer(&WideInteger::read(&bytes, 1024).expect("an entry"))
        })
        .collect()
}

/// The association case's counts for draw `i`: from `h = 2654435761 i mod 2^32`, the tokens
/// `1,000,000 + h`, the two words `1 + h mod 1000` and `1 + (h >> 10) mod 1000` times, the reach
/// `1 + (h >> 20) mod 8`, and a pair from 1 to the most the reach allows.
fn association_drawn(i: u64) -> Association {
    let h = i * 2_654_435_761 % 4_294_967_296;
    let (first, second, reach) = (1 + h % 1000, 1 + (h >> 10) % 1000, 1 + (h >> 20) % 8);
    let pair = 1 + (h >> 3) % (reach * first.min(second));
    Association::new(pair, first, second, 1_000_000 + h, reach as u32).expect("an association")
}

/// The tally cases' 100,000 tokens of so many names: token `i` is `w` followed by the top of
/// `2654435761 i mod 2^32` scaled to the names.
fn tally_tokens(names: u64) -> Vec<String> {
    (0..100_000_u64)
        .map(|i| format!("w{}", ((i * 2_654_435_761 % 4_294_967_296) * names) >> 32))
        .collect()
}

/// The bound the design states for reading a text of claims and making its normal form, from
/// the sizes of the text, the value and the normal form.
fn claims_bound(text: &str, claims: &Claims, found: &Clauses) -> usize {
    let (mut nodes, mut terms, mut comparisons) = (0, 0, 0);
    let mut stack: Vec<&Formula> = claims.claims().iter().map(|(_, f)| f).collect();
    while let Some(formula) = stack.pop() {
        nodes += 1;
        match formula {
            Formula::Compare(left, _, right) => {
                terms += left.len() + right.len();
                comparisons += 1;
            }
            Formula::Not(part) => stack.push(part),
            Formula::And(parts) | Formula::Or(parts) => stack.extend(parts),
            Formula::Implies(first, second) | Formula::Iff(first, second) => {
                stack.push(first);
                stack.push(second);
            }
            _ => {}
        }
    }
    let (declared, named) = (claims.declarations().len(), claims.claims().len());
    let numbers = found.rows.first().map_or(0, |((a, _), _)| a.len());
    let literals: usize = found.clauses.iter().map(Vec::len).sum();
    let read = 168 * nodes + 144 * terms + 336 * named + 192 * declared + text.len();
    let made = found.rows.len() * (32 * numbers + 400)
        + 64 * numbers
        + 36 * comparisons
        + 76 * found.clauses.len()
        + 4 * (literals + nodes + named);
    read + made
}

/// The words of the lex case's text: Porter's examples, 48 of them.
const WORDS: [&str; 48] = [
    "connection",
    "connected",
    "running",
    "generalization",
    "relational",
    "hopefully",
    "agreed",
    "caresses",
    "ponies",
    "cats",
    "feed",
    "motoring",
    "singing",
    "conditional",
    "rational",
    "valency",
    "digitizer",
    "radically",
    "differently",
    "analogous",
    "vietnamization",
    "predication",
    "operator",
    "feudalism",
    "decisiveness",
    "hopefulness",
    "callousness",
    "formality",
    "sensitivity",
    "sensibility",
    "triplicate",
    "formative",
    "formalize",
    "electricity",
    "electrical",
    "hopeful",
    "goodness",
    "revival",
    "allowance",
    "inference",
    "airliner",
    "gyroscopic",
    "adjustable",
    "defensible",
    "irritant",
    "replacement",
    "adjustment",
    "dependent",
];

/// The words of sentence `j` of the lex case's text, in order: twelve of [`WORDS`].
fn sentence_words(j: usize) -> [&'static str; 12] {
    std::array::from_fn(|i| WORDS[(j * 7 + i * 13) % 48])
}

/// The lex case's text: 100 paragraphs of 20 sentences, each of twelve words from a fixed list,
/// the first capitalised, ending in a full stop.
fn lex_text() -> String {
    let sentence = |j: usize| {
        let mut s = sentence_words(j).join(" ");
        s[..1].make_ascii_uppercase();
        s + "."
    };
    (0..100)
        .map(|p| {
            (0..20)
                .map(|q| sentence(p * 20 + q))
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// The learning case's points: 1,000 of 64 values 0 … 4 in four classes, and 1,000 of 64 bits
/// whose class is the first bit or the sixth.
fn learning_points() -> (Vec<Point>, Vec<Point>) {
    let counted = (0..1_000_usize)
        .map(|i| {
            let x = (0..64)
                .map(|j| Rational::integer(((i * 7919 + j * 104_729) % 5) as i128))
                .collect();
            (x, i * 31 % 4)
        })
        .collect();
    let bits = (0..1_000_usize)
        .map(|i| {
            let x: Vec<usize> = (0..64)
                .map(|j| usize::from((i * 7919 + j * 104_729) % 7 < 3))
                .collect();
            let class = x[0] | x[5];
            (
                x.into_iter()
                    .map(|b| Rational::integer(b as i128))
                    .collect(),
                class,
            )
        })
        .collect();
    (counted, bits)
}
