//! The capability index is consistent, and it is the index the design publishes.

use fastwsp::registry::{
    self, Band, Capability, Check, Cost, Guarantee, Relation, Scope, Status, Stratum, CAPABILITIES,
    CONFORMANCE, NOTEBOOK_CHECKS,
};
use std::collections::BTreeSet;
use std::path::Path;

fn count<F: Fn(&Capability) -> bool>(f: F) -> usize {
    CAPABILITIES.iter().filter(|c| f(c)).count()
}

fn mean_cds<'a>(caps: impl Iterator<Item = &'a Capability>) -> String {
    let scores: Vec<u32> = caps.map(|c| u32::from(c.cds())).collect();
    format!(
        "{:.1}",
        f64::from(scores.iter().sum::<u32>()) / scores.len() as f64
    )
}

#[test]
fn codes_are_unique_and_read_module_dash_name() {
    let mut seen = BTreeSet::new();
    for c in CAPABILITIES {
        assert!(seen.insert(c.code), "{} appears twice", c.code);
        assert!(
            c.code.len() <= 24,
            "{}: a code has at most 24 characters",
            c.code
        );
        let (prefix, name) = c.code.split_once('-').expect("a code has a dash");
        assert!(
            !prefix.is_empty() && prefix.bytes().all(|b| b.is_ascii_uppercase()),
            "{}: the prefix is an uppercase module name",
            c.code
        );
        assert!(
            name.split('-').all(|word| {
                !word.is_empty()
                    && word
                        .bytes()
                        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
                    && word.bytes().any(|b| b.is_ascii_uppercase())
            }),
            "{}: the name is capital words joined by dashes",
            c.code
        );
    }
}

#[test]
fn a_credit_is_empty_or_names_authors_and_a_year() {
    for c in CAPABILITIES.iter().filter(|c| !c.credit.is_empty()) {
        let has_year = c
            .credit
            .split(|ch: char| !ch.is_ascii_digit())
            .any(|run| run.len() == 4 && (run.starts_with("19") || run.starts_with("20")));
        assert!(has_year, "{}: a credit names a year: {}", c.code, c.credit);
        assert!(
            c.credit.starts_with(|ch: char| ch.is_uppercase()),
            "{}: a credit starts with an author's name: {}",
            c.code,
            c.credit
        );
    }
}

#[test]
fn a_method_is_named_exactly_when_the_capability_is_not_fastwsps_own() {
    for c in CAPABILITIES {
        match c.relation {
            Relation::Own => assert!(
                c.method.is_empty(),
                "{}: fastwsp's own names no method: {}",
                c.code,
                c.method
            ),
            Relation::AsPublished => assert!(!c.method.is_empty(), "{}: a method", c.code),
            Relation::Extended(departure) => {
                assert!(!c.method.is_empty(), "{}: a method", c.code);
                assert!(!departure.is_empty(), "{}: a departure", c.code);
            }
        }
        if c.relation != Relation::Own {
            assert!(
                !c.credit.is_empty(),
                "{}: a published method is credited to its authors",
                c.code
            );
        }
        for text in [c.method, c.relation.departure()] {
            assert_eq!(text.trim(), text, "{}: no surrounding space", c.code);
            assert!(!text.ends_with('.'), "{}: no closing full stop", c.code);
        }
    }
}

#[test]
fn a_relation_reads_as_one_word_and_its_departure() {
    assert_eq!(Relation::AsPublished.word(), "as published");
    assert_eq!(Relation::Extended("run backwards").word(), "extended");
    assert_eq!(Relation::Own.word(), "own");
    assert_eq!(
        Relation::Extended("run backwards").departure(),
        "run backwards"
    );
    assert_eq!(Relation::AsPublished.departure(), "");
    assert_eq!(Relation::Own.departure(), "");
    let net2wider = registry::find("GROW-NET2WIDER").expect("indexed");
    assert_eq!(
        (net2wider.method, net2wider.relation),
        ("Net2WiderNet", Relation::AsPublished)
    );
    let merge = registry::find("SHRINK-MERGE").expect("indexed");
    assert_eq!(merge.method, "Net2WiderNet");
    assert!(merge.relation.departure().starts_with("run backwards"));
    assert_eq!(
        registry::find("NUM-RATIONAL").map(|c| c.relation),
        Some(Relation::Own)
    );
}

#[test]
fn the_alignments_and_the_scans_are_credited_to_the_papers_read_by_page() {
    let [edit, diff, trie, machine] =
        ["ALIGN-EDIT", "ALIGN-DIFF", "SCAN-TRIE", "SCAN-AHO-CORASICK"]
            .map(|code| registry::find(code).expect("indexed"));
    assert_eq!(
        [edit.credit, diff.credit, trie.credit, machine.credit],
        [
            "Wagner & Fischer 1974",
            "Wagner & Fischer 1974",
            "Fredkin 1960",
            "Aho & Corasick 1975"
        ]
    );
    for c in [edit, diff, trie, machine] {
        let read = format!("{} {}", c.method, c.relation.departure());
        assert!(matches!(c.relation, Relation::Extended(_)), "{}", c.code);
        assert!(read.contains("p. "), "{}: read by page: {read}", c.code);
        for unread in [
            "not yet read",
            "abstract",
            "dictionary",
            "from its definition",
            "from the definition",
        ] {
            assert!(!read.contains(unread), "{}: {unread}: {read}", c.code);
        }
    }
    // Algorithm Y tries a deletion first, so the canonical script is the crate's choice.
    assert!(edit.relation.departure().contains("Algorithm Y"));
    // The longest common subsequence from the same table is the paper's own, in its §5.
    assert!(diff.relation.departure().contains("§5 (p. 173)"));
    assert!(machine.method.contains("Algorithm 1"));
}

#[test]
fn an_entry_is_a_list_of_paths_in_its_own_module() {
    let ident = |w: &str| {
        w.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
            && w.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    };
    for c in CAPABILITIES {
        assert!(!c.entry.is_empty(), "{}: an entry names a path", c.code);
        for (i, path) in c.entry.iter().enumerate() {
            let words: Vec<&str> = path.split("::").collect();
            assert!(
                (2..=3).contains(&words.len()) && words.iter().all(|w| ident(w)),
                "{}: {path} is `module::name` or `module::Type::method`",
                c.code
            );
            assert_eq!(
                words[0],
                c.module(),
                "{}: {path} lies in its module",
                c.code
            );
            assert!(!c.entry[..i].contains(path), "{}: {path} twice", c.code);
        }
    }
}

#[test]
fn a_code_names_its_module_and_the_module_its_stratum() {
    for c in CAPABILITIES {
        let prefix = c.code.split('-').next().unwrap_or_default();
        assert_eq!(
            c.module(),
            prefix.to_ascii_lowercase(),
            "{}: its entry lies in its own module",
            c.code
        );
        assert_eq!(
            Stratum::of_module(c.module()),
            Some(c.stratum),
            "{}: its module belongs to its stratum",
            c.code
        );
    }
}

#[test]
fn module_names_are_unique_and_every_module_has_a_capability() {
    let mut seen = BTreeSet::new();
    for s in Stratum::ALL {
        for m in s.modules() {
            assert!(seen.insert(*m), "module {m} appears in two strata");
            assert!(
                CAPABILITIES.iter().any(|c| c.module() == *m),
                "module {m} has no capability"
            );
        }
    }
}

#[test]
fn the_index_is_grouped_by_stratum_in_dependency_order() {
    let ranks: Vec<u8> = CAPABILITIES.iter().map(|c| c.stratum.rank()).collect();
    assert!(ranks.windows(2).all(|w| w[0] <= w[1]));
}

#[test]
fn anchors_are_sections_or_problem_statements() {
    for c in CAPABILITIES {
        let anchor = c.anchor.strip_prefix("ext ").unwrap_or(c.anchor);
        for part in anchor.split(", ") {
            let section = part.bytes().all(|b| b.is_ascii_digit() || b == b'.')
                && part.starts_with(|ch: char| ch.is_ascii_digit())
                && !part.ends_with('.');
            let problem = part.len() == 2 && part.starts_with('P');
            assert!(section || problem, "{}: anchor part {part:?}", c.code);
        }
    }
}

#[test]
fn every_capability_is_found_by_its_code() {
    for c in CAPABILITIES {
        assert_eq!(registry::find(c.code), Some(c));
    }
    assert_eq!(registry::find("NOPE-NOTHING"), None);
}

#[test]
fn cds_is_the_sum_of_its_four_parts_and_bands_partition_it() {
    for c in CAPABILITIES {
        let sum = c.guarantee.points() + c.check.points() + c.cost.points() + c.scope.points();
        assert_eq!(c.cds(), sum);
        assert!(c.cds() <= 100);
        assert!(c.cds() >= c.band().low());
    }
    for (higher, lower) in Band::ALL.iter().zip(Band::ALL.iter().skip(1)) {
        assert!(higher.low() > lower.low());
        assert_eq!(Band::of(higher.low()), *higher);
        assert_eq!(Band::of(higher.low() - 1), *lower);
    }
}

#[test]
fn the_figures_are_the_ones_the_design_publishes() {
    assert_eq!(CAPABILITIES.len(), 191);
    let by_class: Vec<usize> = Guarantee::ALL
        .iter()
        .map(|g| count(|c| c.guarantee == *g))
        .collect();
    assert_eq!(
        by_class,
        [138, 30, 8, 9, 6],
        "exact, certified, bounded, seeded, open"
    );
    assert_eq!(count(Capability::is_extension), 115);
    let by_relation: Vec<usize> = ["as published", "extended", "own"]
        .iter()
        .map(|w| count(|c| c.relation.word() == *w))
        .collect();
    assert_eq!(by_relation, [10, 93, 88], "as published, extended, own");
    assert_eq!(mean_cds(CAPABILITIES.iter()), "87.5");
    let by_band: Vec<usize> = Band::ALL
        .iter()
        .map(|b| count(|c| c.band() == *b))
        .collect();
    assert_eq!(
        by_band,
        [94, 68, 14, 9, 6],
        "Law, Proof, Bound, Trial, Frontier"
    );
    let by_stratum: Vec<(usize, String)> = Stratum::ALL
        .iter()
        .map(|s| (s.capabilities().count(), mean_cds(s.capabilities())))
        .collect();
    let want = [
        (70, "90.3"),
        (15, "92.2"),
        (28, "91.0"),
        (16, "87.8"),
        (42, "89.9"),
        (12, "74.6"),
        (8, "48.8"),
    ];
    for ((n, mean), (want_n, want_mean)) in by_stratum.iter().zip(want) {
        assert_eq!((*n, mean.as_str()), (want_n, want_mean));
    }
}

#[test]
fn exactly_these_capabilities_are_implemented() {
    // Change this list by hand as capabilities land: it keeps the index honest about where it stands.
    let implemented: Vec<&str> = CAPABILITIES
        .iter()
        .filter(|c| c.status == Status::Implemented)
        .map(|c| c.code)
        .collect();
    assert_eq!(
        implemented,
        [
            "NUM-RATIONAL",
            "NUM-INTERVAL",
            "NUM-FLOAT",
            "NUM-LOG2-FIXED",
            "NUM-COS-FIXED",
            "NUM-SHOWN",
            "NUM-EXP-FIXED",
            "SEED-STREAMS",
            "SEED-ROUND",
            "SEED-CHOICE",
            "NET-VALUE",
            "NET-FORWARD",
            "NET-REJECT-OPTION",
            "NET-SCALED",
            "TEXT-GRAMMAR",
            "TEXT-LENGTH",
            "EDIT-PROGRAM",
            "EDIT-DIFF",
            "EDIT-PROJECT",
            "GATE-VALIDITY",
            "GATE-SPOT-CHECK",
            "BLOCK-VALUE",
            "LEX-SPLIT",
            "LEX-PORTER",
            "LEX-HASHING",
            "LEX-TEXTTILING",
            "LEX-TEXTTILING-DEPTH",
            "LEX-PUNKT",
            "LEX-DUNNING",
            "LEX-PUNKT-TOKEN",
            "VEC-INT8",
            "VEC-INT16",
            "VEC-SPACE",
            "LP-SIMPLEX",
            "LP-STRICT",
            "GRAPH-ROWS",
            "GRAPH-PROPAGATE",
            "BITS-SET",
            "ALIGN-EDIT",
            "ALIGN-DIFF",
            "ALIGN-COMMON-RUN",
            "ALIGN-RESEMBLANCE",
            "SPAN-UNITS",
            "SPAN-COVER",
            "SPAN-NEST",
            "LEX-FOLD-BYTES",
            "GRAPH-ROWS-BYTES",
            "SCAN-TRIE",
            "SCAN-AHO-CORASICK",
            "PICK-DECIDE",
            "PICK-APPORTION",
            "TALLY-PAIRS",
            "TALLY-HEAVY",
            "TALLY-ASSOCIATION",
            "WIDE-INTEGER",
            "WIDE-RATIONAL",
            "TOKEN-SPAN",
            "TOKEN-NAMES",
            "LOGIC-FORMULA",
            "GRAPH-COMPONENTS",
            "GRAPH-STRONG",
            "FACT-STORE",
            "FACT-MERGE",
            "PATTERN-DERIVATIVE",
            "ASSIGN-MATCHING",
            "ASSIGN-COST",
            "WIDE-FLOAT",
            "WIDE-ROUND",
            "WIDE-ULPS",
            "WIDE-BAREISS",
            "COUNT-PARAMS",
            "COUNT-EDIT",
            "COUNT-COMPILED",
            "COUNT-SIGNATURE",
            "COUNT-ROUNDING",
            "SYM-PERMUTE",
            "SYM-RESCALE",
            "SYM-SIGN-FLIP",
            "SYM-CANONICAL",
            "SYM-COPY",
            "TABLE-EXHAUSTIVE",
            "TABLE-SAME-FUNCTION",
            "TABLE-AGREEMENT",
            "TABLE-SUPPORT",
            "TABLE-KEEP",
            "BUILD-STEP",
            "BUILD-MCCULLOCH-PITTS",
            "BUILD-PARITY",
            "BUILD-PRIORITY",
            "BUILD-DECISION-LIST",
            "BUILD-PIECEWISE",
            "BUILD-SOFT-STEP",
            "BUILD-SYMMETRIC",
            "BUILD-TRUTH-TABLE",
            "BUILD-RECIPE",
            "GROW-SILENT-UNIT",
            "GROW-NET2WIDER",
            "GROW-NET2DEEPER",
            "GROW-DEEPER-TANH",
            "GROW-SILENT-INPUT",
            "DATA-RULE-TABLE",
            "DATA-OBSERVED-TABLE",
            "DATA-COUNT-THEN-COMPILE",
            "DATA-EVERY-DRAW",
            "DATA-TWINS",
            "DATA-SPLIT",
            "DATA-TABLE-BYTES",
            "DATA-NAIVE-BAYES",
            "DATA-BAYES-PREFIX",
            "FAULT-VARAM",
            "FAULT-INVISIBLE",
            "CONCEPT-CLOSURE",
            "CONCEPT-IMPLICATIONS",
            "BOUND-INTERVAL",
            "BOUND-LINEAR-RELAXATION",
            "BOUND-BRANCH-AND-BOUND",
            "BOUND-SAFE-DECISION",
            "BOUND-UNIT-STATUS",
            "READ-DECISION-LIST",
            "READ-GRADE",
            "READ-STRUCTURE",
            "READ-POSITION",
            "READ-GENERAL",
            "SHRINK-DEAD",
            "SHRINK-MERGE",
            "SHRINK-SILENT",
            "SHRINK-IDENTITY",
            "SHRINK-UNHEARD-INPUT",
            "INFER-HORN",
            "ORACLE-BUDGET",
            "ORACLE-FREE-GATES",
            "ORACLE-HOST",
            "ORACLE-BATCH",
            "ORACLE-RESCORE",
            "ORACLE-RUN-BYTES",
            "STAT-STANDARD-ERROR",
            "STAT-OPTIMIZERS-CURSE",
            "STAT-OFFER",
            "STAT-WIDTH-DEPTH",
            "STAT-GAINS",
            "STAT-PREREGISTERED",
            "STAT-SELECTIVE",
            "STAT-SELECTIVE-LEAN",
            "STAT-TWO-WAY-ANOVA",
            "STAT-PERMUTATION-TEST",
            "STAT-COHEN-KAPPA",
            "STAT-SCOTT-PI",
            "STAT-PK",
            "STAT-WINDOWDIFF",
            "STAT-INFORMATION-GAIN",
            "STAT-MCNEMAR",
            "STAT-MCNEMAR-MID-P",
            "STAT-FLEISS",
            "STAT-PERMUTATION-BLOCK",
            "RANK-BM25",
            "RANK-PAGERANK",
            "RANK-PRECISION-AT-K",
            "RANK-AVERAGE-PRECISION",
            "RANK-DCG",
            "RANK-NDCG",
            "LEDGER-HASH-CHAIN",
            "SCORE-CONFUSION",
            "SCORE-PAIRS-IN-ORDER",
            "LEDGER-REPLAY",
            "LEDGER-CLAIM",
            "LEDGER-SUPERSEDE",
            "LEDGER-EXPOSURE",
            "RANK-COLLECTION-BYTES",
            "RANK-MATCH",
            "SAMPLE-QUANTILE",
            "SAMPLE-PROPORTION",
            "ARM-NO-EDIT",
            "ARM-REFERENCE",
            "ARM-PLACEBO",
            "ARM-RANDOM-SEARCH",
            "ARM-MAJORITY",
            "ARM-TRAINED",
            "REPAIR-VISIBLE",
            "REPAIR-INVISIBLE",
            "REPAIR-BY-READING",
            "REPAIR-PERCEPTRON",
            "REPAIR-WINNOW",
            "CHOOSE-BEST-OF-K",
            "TASK-PROBLEMS",
            "PROTOCOL-RUN",
            "SOCKET-PROGRAMMER",
            "SOCKET-ZERO-FEEDBACK",
            "SOCKET-BUDGETED",
            "SOCKET-RECIPE",
            "SOCKET-READER",
            "SOCKET-HEALTHY",
        ]
    );
}

#[test]
fn the_conformance_groups_hold_the_notebooks_checks() {
    let chapters: Vec<u8> = CONFORMANCE.iter().map(|g| g.chapter).collect();
    assert_eq!(
        chapters,
        (1..=15).collect::<Vec<u8>>(),
        "one group per chapter"
    );
    assert_eq!(
        CONFORMANCE.iter().map(|g| g.total()).sum::<u16>(),
        NOTEBOOK_CHECKS
    );
    assert_eq!(NOTEBOOK_CHECKS, 165);
}

#[test]
fn each_part_of_cds_falls_from_its_best_to_0_and_the_four_bests_make_100() {
    let parts: [&[u8]; 4] = [
        &Guarantee::ALL.map(Guarantee::points),
        &Check::ALL.map(Check::points),
        &Cost::ALL.map(Cost::points),
        &Scope::ALL.map(Scope::points),
    ];
    for points in parts {
        assert!(points.windows(2).all(|w| w[0] > w[1]), "{points:?}");
        assert_eq!(points.last(), Some(&0), "{points:?}");
    }
    assert_eq!(parts.iter().map(|p| u32::from(p[0])).sum::<u32>(), 100);
}

#[test]
fn the_words_the_tables_print_are_distinct_and_in_their_form() {
    for g in Guarantee::ALL {
        assert_eq!(g.letter(), g.word()[..1].to_uppercase(), "{g:?}");
    }
    let letters: BTreeSet<&str> = Guarantee::ALL.iter().map(|g| g.letter()).collect();
    assert_eq!(letters.len(), Guarantee::ALL.len());
    let bands: BTreeSet<&str> = Band::ALL.iter().map(|b| b.name()).collect();
    assert_eq!(bands.len(), Band::ALL.len());
    assert!(bands.iter().all(|b| b[..1] == b[..1].to_uppercase()));
    assert_eq!(
        [Status::Planned, Status::Implemented].map(Status::word),
        ["planned", "implemented"]
    );
    let questions: BTreeSet<&str> = Stratum::ALL.iter().map(|s| s.question()).collect();
    assert_eq!(questions.len(), Stratum::ALL.len());
    assert!(
        questions
            .iter()
            .all(|q| q.ends_with('?') && q.matches('?').count() == 1),
        "each stratum asks one question"
    );
}

#[test]
fn each_conformance_group_names_its_rust_port() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    for group in CONFORMANCE {
        let file = format!("{}.rs", group.file());
        assert!(tests.join(&file).is_file(), "tests/{file} is missing");
    }
}

/// The capability with this code; every declared edge names one.
fn cap(code: &str) -> &'static Capability {
    registry::find(code).unwrap_or_else(|| panic!("{code} is no capability"))
}

/// What is left once every capability whose rests-on are all placed is placed, again and again
/// (Kahn's algorithm): empty exactly when rests-on has no loop.
fn unplaced<'a>(caps: &[(&'a str, &[&'a str])]) -> Vec<&'a str> {
    let mut placed = BTreeSet::new();
    loop {
        let next: Vec<&str> = caps
            .iter()
            .filter(|(a, on)| !placed.contains(a) && on.iter().all(|b| placed.contains(b)))
            .map(|(a, _)| *a)
            .collect();
        if next.is_empty() {
            break;
        }
        placed.extend(next);
    }
    caps.iter()
        .map(|(a, _)| *a)
        .filter(|a| !placed.contains(a))
        .collect()
}

/// Whether `a` rests on `b`, directly or through others.
fn rests_through(a: &Capability, b: &str) -> bool {
    let mut seen = BTreeSet::new();
    let mut stack: Vec<&str> = a.rests_on.to_vec();
    while let Some(x) = stack.pop() {
        if x == b {
            return true;
        }
        if seen.insert(x) {
            stack.extend(cap(x).rests_on);
        }
    }
    false
}

#[test]
fn a_declared_edge_names_another_capability_once_in_index_order() {
    let at = |code: &str| CAPABILITIES.iter().position(|c| c.code == code);
    for c in CAPABILITIES {
        for (what, codes) in [
            ("rests on", c.rests_on),
            ("carries", c.carries),
            ("is checked by", c.checked_by),
        ] {
            let places: Vec<usize> = codes
                .iter()
                .map(|b| at(b).unwrap_or_else(|| panic!("{} {what} {b}, no capability", c.code)))
                .collect();
            assert!(
                places.windows(2).all(|w| w[0] < w[1]),
                "{} {what}: each once, in index order",
                c.code
            );
            assert!(!codes.contains(&c.code), "{} {what} itself", c.code);
        }
        for b in c.rests_on {
            assert!(
                !c.carries.contains(b),
                "{} both rests on and carries {b}",
                c.code
            );
        }
    }
}

#[test]
fn nothing_rests_on_or_carries_a_later_stratum() {
    for c in CAPABILITIES {
        for b in c.rests_on.iter().chain(c.carries) {
            assert!(
                cap(b).stratum.rank() <= c.stratum.rank(),
                "{} ({}) reaches {b} ({})",
                c.code,
                c.stratum.name(),
                cap(b).stratum.name()
            );
        }
    }
}

#[test]
fn rests_on_has_no_loop() {
    let caps: Vec<(&str, &[&str])> = CAPABILITIES.iter().map(|c| (c.code, c.rests_on)).collect();
    assert_eq!(unplaced(&caps), Vec::<&str>::new());
    // A planted loop, and one that rests on it, are what is left.
    let planted: [(&str, &[&str]); 4] =
        [("A", &[]), ("B", &["A", "C"]), ("C", &["B"]), ("D", &["C"])];
    assert_eq!(unplaced(&planted), ["B", "C", "D"]);
}

#[test]
fn no_checker_rests_on_what_it_checks() {
    for c in CAPABILITIES {
        for b in c.checked_by {
            assert!(
                !rests_through(cap(b), c.code),
                "{} is checked by {b}, which rests on it",
                c.code
            );
        }
    }
}

/// Edges along which a law of composition does not hold as the registry states it, each with why.
const GUARANTEE_HELD_BY: &[(&str, &str, &str)] = &[
    (
        "TABLE-AGREEMENT",
        "TABLE-KEEP",
        "the fold refuses the k commonest, so only exact keeps",
    ),
    (
        "TABLE-SUPPORT",
        "TABLE-KEEP",
        "the fold refuses the k commonest, so only exact keeps",
    ),
    (
        "DATA-COUNT-THEN-COMPILE",
        "TABLE-KEEP",
        "exact with all, only and last; bounded with the k commonest",
    ),
    (
        "STAT-SELECTIVE",
        "TABLE-KEEP",
        "the fold refuses the k commonest, so only exact keeps",
    ),
    (
        "STAT-SELECTIVE-LEAN",
        "TABLE-KEEP",
        "the fold refuses the k commonest, so only exact keeps",
    ),
    (
        "ORACLE-HOST",
        "ORACLE-BATCH",
        "the seed picks the batch, and the score on it is exact",
    ),
    (
        "LEDGER-REPLAY",
        "ORACLE-BATCH",
        "replay needs the batches reproducible from the seed",
    ),
    (
        "STAT-INFORMATION-GAIN",
        "NUM-LOG2-FIXED",
        "its stated error is enclosed, and an order is read only where the ends are apart",
    ),
    (
        "RANK-DCG",
        "NUM-LOG2-FIXED",
        "its stated error is enclosed: each term lies between the ends it gives",
    ),
    (
        "RANK-NDCG",
        "NUM-LOG2-FIXED",
        "its stated error is enclosed: each quotient is of two intervals that hold the DCGs",
    ),
    (
        "LEX-PUNKT",
        "NUM-LOG2-FIXED",
        "its stated error is enclosed, and a verdict is read only where the ends clear the threshold",
    ),
    (
        "LEX-DUNNING",
        "NUM-LOG2-FIXED",
        "its stated error is enclosed, and a threshold is read only where the ends clear it",
    ),
    (
        "RANK-MATCH",
        "NUM-LOG2-FIXED",
        "its stated error is in the slack, and a lead is read only where it clears the margin and the slack",
    ),
    (
        "RANK-MATCH",
        "RANK-BM25",
        "a score's distance below the real one is the slack, and a lead is read only where it clears the margin and the slack",
    ),
    (
        "DATA-BAYES-PREFIX",
        "NUM-LOG2-FIXED",
        "its stated error is in the width, and a prefix is read only where the lead clears the bar and the width",
    ),
    (
        "DATA-BAYES-PREFIX",
        "DATA-NAIVE-BAYES",
        "each score's distance below the real one is in the width, and a prefix is read only where the lead clears the bar and the width",
    ),
    (
        "TALLY-ASSOCIATION",
        "NUM-LOG2-FIXED",
        "its stated error is enclosed: each end is widened past it, and the order and the threshold are exact",
    ),
    (
        "VEC-SPACE",
        "VEC-INT8",
        "a guard reads only the coding and the dimension of a set, never a code",
    ),
    (
        "VEC-SPACE",
        "VEC-INT16",
        "a guard reads only the coding and the dimension of a set, never a code",
    ),
];
const COST_HELD_BY: &[(&str, &str, &str)] = &[
    (
        "BUILD-RECIPE",
        "BUILD-TRUTH-TABLE",
        "a truth table's recipe holds its rows",
    ),
    (
        "DATA-TWINS",
        "DATA-RULE-TABLE",
        "a twin is made of the table it is given",
    ),
    (
        "LEDGER-REPLAY",
        "DATA-RULE-TABLE",
        "replay rebuilds only the eight catalogue tables",
    ),
    (
        "SAMPLE-QUANTILE",
        "WIDE-INTEGER",
        "the wide numbers are held to a fixed number of limbs",
    ),
    (
        "SAMPLE-QUANTILE",
        "WIDE-RATIONAL",
        "the wide numbers are held to a fixed number of limbs",
    ),
    (
        "ARM-TRAINED",
        "NUM-FLOAT",
        "Float's arithmetic only, one operation at a time",
    ),
    (
        "TASK-PROBLEMS",
        "TABLE-SAME-FUNCTION",
        "over the domain the task holds: a pass a point",
    ),
    (
        "TASK-PROBLEMS",
        "READ-GRADE",
        "over the domain the task holds: a pass a point",
    ),
    (
        "PROTOCOL-RUN",
        "TABLE-EXHAUSTIVE",
        "over the domain the task holds: a pass a point",
    ),
    (
        "TALLY-ASSOCIATION",
        "TALLY-PAIRS",
        "reads four counts of a fold already made",
    ),
    (
        "WIDE-FLOAT",
        "WIDE-INTEGER",
        "one division whose quotient is one digit, and products with at most 17 limbs",
    ),
    (
        "WIDE-FLOAT",
        "WIDE-RATIONAL",
        "one division whose quotient is one digit, and products with at most 17 limbs",
    ),
];
const SCOPE_HELD_BY: &[(&str, &str, &str)] = &[
    ("SYM-COPY", "SYM-RESCALE", "rescales ReLU units only"),
    ("SYM-COPY", "SYM-SIGN-FLIP", "flips tanh units only"),
    (
        "READ-GENERAL",
        "READ-STRUCTURE",
        "synthesizes where the structure reader reads nothing",
    ),
];

/// The edges A rests on B along which `wider(A, B)`, less those `held` names, and the named
/// edges that no longer need it.
fn composition(
    wider: impl Fn(&Capability, &Capability) -> bool,
    held: &[(&str, &str, &str)],
) -> (Vec<String>, Vec<String>) {
    let mut broken = Vec::new();
    for c in CAPABILITIES {
        for b in c.rests_on.iter().map(|b| cap(b)) {
            if wider(c, b) && !held.iter().any(|(x, y, _)| (*x, *y) == (c.code, b.code)) {
                broken.push(format!("{} -> {}", c.code, b.code));
            }
        }
    }
    let stale = held
        .iter()
        .filter(|(a, b, _)| !(cap(a).rests_on.contains(b) && wider(cap(a), cap(b))))
        .map(|(a, b, _)| format!("{a} -> {b}"))
        .collect();
    (broken, stale)
}

#[test]
fn a_guarantee_is_no_stronger_than_what_it_rests_on() {
    let (broken, stale) = composition(
        |a, b| a.guarantee.points() > b.guarantee.points(),
        GUARANTEE_HELD_BY,
    );
    assert_eq!((broken, stale), (vec![], vec![]));
}

#[test]
fn a_cost_law_is_no_cheaper_than_what_it_rests_on() {
    let (broken, stale) = composition(|a, b| a.cost.points() > b.cost.points(), COST_HELD_BY);
    assert_eq!((broken, stale), (vec![], vec![]));
}

#[test]
fn a_scope_is_no_wider_than_what_it_rests_on() {
    // Exact rationals refuse tanh; a capability computes in them only what they hold.
    let (broken, stale) = composition(
        |a, b| b.code != "NUM-RATIONAL" && a.scope.points() > b.scope.points(),
        SCOPE_HELD_BY,
    );
    assert_eq!((broken, stale), (vec![], vec![]));
}

#[test]
fn the_declared_edges_are_the_ones_read() {
    let count = |f: fn(&Capability) -> usize| CAPABILITIES.iter().map(f).sum::<usize>();
    assert_eq!(
        [
            count(|c| c.rests_on.len()),
            count(|c| c.carries.len()),
            count(|c| c.checked_by.len())
        ],
        [412, 119, 49]
    );
    assert!(cap("SHRINK-DEAD").rests_on.contains(&"BOUND-UNIT-STATUS"));
    assert!(cap("REPAIR-WINNOW").carries.contains(&"REPAIR-PERCEPTRON"));
    assert!(cap("NET-VALUE").carries.contains(&"NUM-FLOAT"));
    assert!(cap("NUM-FLOAT").rests_on.contains(&"NET-VALUE"));
    assert_eq!(
        cap("SYM-CANONICAL").checked_by,
        ["SYM-PERMUTE", "SYM-RESCALE", "SYM-SIGN-FLIP"]
    );
    // A batch draws itself on the stream it is given, and the host rests on the batch.
    assert_eq!(
        cap("ORACLE-BATCH").entry,
        ["oracle::Batch", "oracle::Batch::draw"]
    );
    assert_eq!(cap("ORACLE-BATCH").rests_on, ["SEED-STREAMS"]);
    assert!(cap("ORACLE-HOST").rests_on.contains(&"ORACLE-BATCH"));
    assert!(!cap("ORACLE-HOST").carries.contains(&"ORACLE-BATCH"));
    // The protocol run copies the whole network for each repeat: polynomial.
    assert_eq!(cap("PROTOCOL-RUN").cost, Cost::Polynomial);
    assert_eq!(cap("PROTOCOL-RUN").cds(), 90);
}
