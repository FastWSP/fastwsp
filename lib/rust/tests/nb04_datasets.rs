//! The notebook's checks of NB §4, the datasets: one test for each, under the claim it ports.
//!
//! A check that draws from a seed is a public function of the seed, `…_under`: its test runs it
//! under the notebook's seed, and `seeds.rs` under seeds 0 … 99.

use fastwsp::ground::net::{Mode, Network};
use fastwsp::ground::num::Rational;
use fastwsp::ground::seed::Seed;
use fastwsp::ground::text::{parse, render, Digits};
use fastwsp::law::count::{compiled_size, params, Layout};
use fastwsp::law::table::{
    agreement, majority_floor, score, support, tabulate, Keep, Point, Role, SupportFold,
};
use fastwsp::make::build::compile_rules;
use fastwsp::make::data::{
    check_every_draw, feature_twin, from_points, from_rule, relabel_twin, split, split_given,
    Observed, ObservedFold, Points, Split, SplitGiven, Table, MINIMUM,
};
use fastwsp::make::fault::is_invisible;
use fastwsp::Error;
use std::collections::BTreeSet;

/// The seed the notebook's checks use.
const NOTEBOOK: Seed = Seed(20_261_204);

/// The seven rule tables.
const RULE_TABLES: [&str; 7] = ["D1", "D2", "D3", "D4", "D5", "D6", "D7"];

/// The shape `(d, L, r, a)` of a compiled rule table (NB §3.5).
type Shape = (u64, u64, u64, u64);

/// The six rule tables the compiler builds, and the shape of each.
const COMPILED: [(&str, Shape); 6] = [
    ("D1", (1, 1, 1, 2)),
    ("D2", (1, 2, 1, 2)),
    ("D3", (2, 2, 1, 2)),
    ("D5", (3, 3, 3, 3)),
    ("D6", (2, 3, 1, 2)),
    ("D7", (2, 2, 2, 3)),
];

/// The five tables of 64 points or more.
const SPLIT: [&str; 5] = ["D4", "D5", "D6", "D7", "D8"];

fn one() -> Rational {
    Rational::integer(1)
}

/// The share of `points` a network answers right: by class, or by the exact value on the table
/// of a curve.
fn agreement_on(net: &Network<Rational>, points: &Points) -> Result<Rational, Error> {
    match points {
        Points::Classes(p) => agreement(net, p, Mode::Exact),
        Points::Values(p) => {
            let rows: Vec<_> = p.iter().map(|(x, y)| (x.clone(), vec![*y])).collect();
            score(net, &rows)
        }
    }
}

/// The number of weights of a network.
fn size(net: &Network<Rational>) -> Result<u128, Error> {
    let widths: Vec<u64> = net.widths().iter().map(|&w| w as u64).collect();
    params(&widths)
}

fn r(n: i128) -> Rational {
    Rational::integer(n)
}

/// A table's points, which are classes.
fn classes(points: &Points) -> &[Point] {
    let Points::Classes(p) = points else {
        unreachable!("the table has classes")
    };
    p
}

fn text(net: &Network<Rational>) -> String {
    render(net, fastwsp::ground::text::Layout::Dense, Digits::Exact)
}

/// The domain of the observed examples: x0 in 0 … 2, x1 in 0 … 1.
fn three_by_two() -> Vec<Vec<Rational>> {
    vec![vec![r(0), r(1), r(2)], vec![r(0), r(1)]]
}

fn abc() -> Vec<String> {
    ["a", "b", "c"].map(String::from).to_vec()
}

/// The 8 observed points of the examples: (0, 0) seen twice as a and once as b.
fn eight_points() -> Vec<Point> {
    [
        ([0, 0], 0),
        ([0, 0], 0),
        ([0, 0], 1),
        ([1, 1], 1),
        ([2, 0], 2),
        ([2, 1], 0),
        ([1, 0], 1),
        ([1, 0], 1),
    ]
    .map(|(x, y)| (x.map(r).to_vec(), y))
    .to_vec()
}

/// D5's points with fuel under 7, as an observed table, and the 64 with fuel 7.
fn d5_inner_and_fuel_7(d5: &Table) -> Result<(Observed, Vec<Point>), Error> {
    let (inner, report): (Vec<Point>, Vec<Point>) = classes(&d5.points)
        .iter()
        .cloned()
        .partition(|(x, _)| x[0] < r(7));
    Ok((from_points(&d5.domain, &d5.classes, &inner)?, report))
}

/// `bytes` with the first `from` replaced by `to`.
fn replace_once(bytes: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    let at = bytes
        .windows(from.len())
        .position(|w| w == from)
        .expect("present");
    [&bytes[..at], to, &bytes[at + from.len()..]].concat()
}

/// Every point of `parts`, as `(x, label)` with the label a class number or a value, sorted.
fn sorted(parts: &[&Points]) -> Vec<(Vec<Rational>, Rational)> {
    let mut all = Vec::new();
    for part in parts {
        match part {
            Points::Classes(p) => all.extend(
                p.iter()
                    .map(|(x, y)| (x.clone(), Rational::integer(*y as i128))),
            ),
            Points::Values(p) => all.extend(p.iter().cloned()),
        }
    }
    all.sort();
    all
}

fn tables(names: &[&str], seed: Seed) -> Result<Vec<Table>, Error> {
    names.iter().map(|n| from_rule(n, Some(seed))).collect()
}

/// Table `name` under `seed` has `points` points, and its reference answers all of them right.
fn the_reference_is_right(name: &str, seed: Option<Seed>, points: usize) -> Result<Table, Error> {
    let table = from_rule(name, seed)?;
    assert_eq!(table.points.len(), points);
    assert_eq!(agreement_on(&table.reference, &table.points)?, one());
    Ok(table)
}

/// D1 threshold: the reference network is right on all 16 points
#[test]
fn d1_the_reference_is_right_on_all_16_points() -> Result<(), Error> {
    d1_the_reference_is_right_on_all_16_points_under(NOTEBOOK)
}

pub fn d1_the_reference_is_right_on_all_16_points_under(seed: Seed) -> Result<(), Error> {
    the_reference_is_right("D1", Some(seed), 16).map(drop)
}

/// D2 interval: the reference network is right on all 32 points
#[test]
fn d2_the_reference_is_right_on_all_32_points() -> Result<(), Error> {
    d2_the_reference_is_right_on_all_32_points_under(NOTEBOOK)
}

pub fn d2_the_reference_is_right_on_all_32_points_under(seed: Seed) -> Result<(), Error> {
    the_reference_is_right("D2", Some(seed), 32).map(drop)
}

/// D3 xor: the reference network is right on all 4 points
#[test]
fn d3_the_reference_is_right_on_all_4_points() -> Result<(), Error> {
    the_reference_is_right("D3", None, 4).map(drop)
}

/// D4 parity: the reference network is right on all 64 points
#[test]
fn d4_the_reference_is_right_on_all_64_points() -> Result<(), Error> {
    the_reference_is_right("D4", None, 64).map(drop)
}

/// D5 dispatch: the reference network is right on all 512 points
#[test]
fn d5_the_reference_is_right_on_all_512_points() -> Result<(), Error> {
    let table = the_reference_is_right("D5", None, 512)?;
    let Points::Classes(points) = &table.points else {
        unreachable!("D5 has classes")
    };
    assert_eq!(majority_floor(points)?, Rational::new(275, 512)?);
    Ok(())
}

/// D6 region: the reference network is right on all 256 points
#[test]
fn d6_the_reference_is_right_on_all_256_points() -> Result<(), Error> {
    d6_the_reference_is_right_on_all_256_points_under(NOTEBOOK)
}

pub fn d6_the_reference_is_right_on_all_256_points_under(seed: Seed) -> Result<(), Error> {
    the_reference_is_right("D6", Some(seed), 256).map(drop)
}

/// D7 paddle: the reference network is right on all 100 points
#[test]
fn d7_the_reference_is_right_on_all_100_points() -> Result<(), Error> {
    let table = the_reference_is_right("D7", None, 100)?;
    let Points::Classes(points) = &table.points else {
        unreachable!("D7 has classes")
    };
    assert_eq!(majority_floor(points)?, Rational::new(45, 100)?);
    Ok(())
}

/// D8 curve: the reference network reproduces the curve with error exactly 0
#[test]
fn d8_the_reference_reproduces_the_curve_exactly() -> Result<(), Error> {
    d8_the_reference_reproduces_the_curve_exactly_under(NOTEBOOK)
}

pub fn d8_the_reference_reproduces_the_curve_exactly_under(seed: Seed) -> Result<(), Error> {
    the_reference_is_right("D8", Some(seed), 65).map(drop)
}

/// the size law (d+1) 2L + (2L+1) r + (r+1) a gives the weight count of all six compiled
/// references: 11, 17, 21, 57, 29 and 31
#[test]
fn the_size_law_counts_the_six_compiled_references() -> Result<(), Error> {
    the_size_law_counts_the_six_compiled_references_under(NOTEBOOK)
}

pub fn the_size_law_counts_the_six_compiled_references_under(seed: Seed) -> Result<(), Error> {
    let expected = [11, 17, 21, 57, 29, 31];
    let mut counted = Vec::new();
    let mut by_law = Vec::new();
    for (name, (d, l, r, a)) in COMPILED {
        counted.push(size(&from_rule(name, Some(seed))?.reference)?);
        by_law.push(compiled_size(d, l, r, a, Layout::Weighted)?);
    }
    assert_eq!(counted, expected);
    assert_eq!(by_law, expected);
    Ok(())
}

/// none of the 406 tables the seed could draw for D1, D2 and D6 has a single class: the smaller
/// class is never below 25.0% (D1), 12.5% (D2) and 9.8% (D6)
#[test]
fn no_table_the_seed_could_draw_has_a_single_class() -> Result<(), Error> {
    let draws = ["D1", "D2", "D6"]
        .map(check_every_draw)
        .into_iter()
        .collect::<Result<Vec<_>, Error>>()?;
    assert_eq!(
        draws.iter().map(|d| d.count).collect::<Vec<_>>(),
        [9, 72, 325]
    );
    assert_eq!(
        draws.iter().map(|d| d.smallest_share).collect::<Vec<_>>(),
        [
            Rational::new(1, 4)?,
            Rational::new(1, 8)?,
            Rational::new(25, 256)?
        ]
    );
    Ok(())
}

/// and the compiler is right on every point of all 406 of them
#[test]
fn the_compiler_is_right_on_every_draw() -> Result<(), Error> {
    for name in ["D1", "D2", "D6"] {
        assert!(check_every_draw(name)?.compiler_exact);
    }
    Ok(())
}

/// the priority layer: all six rule tables compile to networks that are right on every point,
/// answer with exactly one output at 1, use only -1, 0 and 1 after the second layer, and have the
/// size (d+1) 2L + (2L+1) r + (r+1) r + (r+1) a: 13, 19, 23, 69, 31 and 37
#[test]
fn the_priority_layer_compiles_all_six_rule_tables() -> Result<(), Error> {
    the_priority_layer_compiles_all_six_rule_tables_under(NOTEBOOK)
}

pub fn the_priority_layer_compiles_all_six_rule_tables_under(seed: Seed) -> Result<(), Error> {
    let unit: BTreeSet<Rational> = [-1, 0, 1].map(Rational::integer).into();
    let mut counted = Vec::new();
    let mut by_law = Vec::new();
    for (name, (d, l, r, a)) in COMPILED {
        let t = from_rule(name, Some(seed))?;
        let default = t.default.expect("a rule table has a default");
        let net = compile_rules(
            &t.rules,
            default,
            t.classes.len(),
            &t.domain,
            Layout::Layered,
        )?;
        assert_eq!(agreement_on(&net, &t.points)?, one());
        for (_, mut out) in tabulate(&net, &t.domain)? {
            out.sort();
            let mut one_hot = vec![Rational::integer(0); out.len() - 1];
            one_hot.push(one());
            assert_eq!(out, one_hot);
        }
        let mut after_the_second = net.weights_of(Some("L3"))?;
        after_the_second.extend(net.weights_of(Some("L4"))?);
        assert!(after_the_second.iter().all(|w| unit.contains(w)));
        counted.push(size(&net)?);
        by_law.push(compiled_size(d, l, r, a, Layout::Layered)?);
    }
    assert_eq!(counted, by_law);
    assert_eq!(counted, [13, 19, 23, 69, 31, 37]);
    Ok(())
}

/// D3 xor: a network written by hand is also exact with 12 weights against the compiler's 21
#[test]
fn d3_a_network_by_hand_is_exact_with_12_weights() -> Result<(), Error> {
    let hand = parse(
        "arch 2-2-2 relu linear\nL1.W[:, :] = [1, 1, 1, 1]\nL1.b[:] = [0, -1]\n\
         L2.W[:, :] = [-1, 2, 1, -2]\nL2.b[:] = [1, 0]",
    )?;
    let table = from_rule("D3", None)?;
    assert_eq!(agreement_on(&hand, &table.points)?, one());
    assert_eq!((size(&hand)?, size(&table.reference)?), (12, 21));
    Ok(())
}

/// an observed table is stated against its ceiling: of 8 points on a 3 x 2 domain, with (0, 0) seen
/// twice as a and once as b, the majority lookup gets 7/8 right, which is the ceiling, and (0, 0)
/// is the one conflict; without the b the ceiling is 1 and nothing conflicts
#[test]
fn an_observed_table_is_stated_against_its_ceiling() -> Result<(), Error> {
    let points = eight_points();
    let observed = from_points(&three_by_two(), &abc(), &points)?;
    assert_eq!(observed.ceiling, Rational::new(7, 8)?);
    assert_eq!(observed.conflicts, [vec![r(0), r(0)]]);
    let reference = &observed.table.reference;
    assert_eq!(
        agreement(reference, classes(&observed.table.points), Mode::Exact)?,
        observed.ceiling
    );
    let without_b: Vec<Point> = points[..2].iter().chain(&points[3..]).cloned().collect();
    let clean = from_points(&three_by_two(), &abc(), &without_b)?;
    assert_eq!((clean.ceiling, clean.conflicts.len()), (one(), 0));
    assert_eq!(
        agreement(
            &clean.table.reference,
            classes(&clean.table.points),
            Mode::Exact
        )?,
        one()
    );
    Ok(())
}

/// a report part given from outside is kept apart: D5's 448 points with fuel under 7 are split into
/// aim and select, the 64 with fuel 7 are the report part exactly as given, sharing no input with
/// the table; given with the whole of D5, all 64 inputs are shared; 15 points, under the minimum of
/// 16, are refused
#[test]
fn a_report_part_given_from_outside_is_kept_apart() -> Result<(), Error> {
    a_report_part_given_from_outside_is_kept_apart_under(NOTEBOOK)
}

pub fn a_report_part_given_from_outside_is_kept_apart_under(seed: Seed) -> Result<(), Error> {
    let d5 = from_rule("D5", None)?;
    let (inner, report) = d5_inner_and_fuel_7(&d5)?;
    let given = split_given(&inner.table, &report, seed, MINIMUM)?;
    let parts = &given.split;
    assert_eq!(
        classes(&parts.aim).len() + classes(&parts.select).len(),
        448
    );
    assert_eq!(classes(&parts.report), report.as_slice());
    assert!(given.shared.is_empty());
    assert_eq!(split_given(&d5, &report, seed, MINIMUM)?.shared.len(), 64);
    let short = split_given(&inner.table, &report[..15], seed, MINIMUM);
    assert_eq!(short.unwrap_err().name(), "OutsideDomain");
    Ok(())
}

/// counting, then compiling, gives the observed table's lookup: folded one point at a time, or in
/// two folds merged, the 8 points give the rules, ceiling and conflicts that from_points gives; a
/// fold that keeps the last 3 saw 8 and kept 3, and a point of the report part is refused, because
/// it never teaches
#[test]
fn counting_then_compiling_gives_the_observed_tables_lookup() -> Result<(), Error> {
    let (domain, points) = (three_by_two(), eight_points());
    let observed = from_points(&domain, &abc(), &points)?;
    let mut one_by_one = ObservedFold::new(&domain, &abc(), Keep::All)?;
    for (x, y) in &points {
        one_by_one.add(x, *y, Role::Aim)?;
    }
    let mut first = ObservedFold::new(&domain, &abc(), Keep::All)?;
    first.add_all(&points[..5], Role::Aim)?;
    let mut second = ObservedFold::new(&domain, &abc(), Keep::All)?;
    let rest: Vec<Point> = points[5..].iter().rev().cloned().collect();
    second.add_all(&rest, Role::Select)?;
    first.merge(&second)?;
    for fold in [&one_by_one, &first] {
        let lookup = fold.result()?;
        assert_eq!(lookup.rules, observed.table.rules);
        assert_eq!(
            (lookup.ceiling, &lookup.conflicts),
            (observed.ceiling, &observed.conflicts)
        );
        assert_eq!(text(&lookup.reference), text(&observed.table.reference));
    }
    let mut last = ObservedFold::new(&domain, &abc(), "last 3".parse()?)?;
    last.add_all(&points, Role::Aim)?;
    assert_eq!((last.seen(), last.kept()), (8, 3));
    let taught = one_by_one.add(&[r(0), r(0)], 0, Role::Report);
    assert_eq!(taught.unwrap_err().name(), "OutsideDomain");
    Ok(())
}

/// a table and its parts are kept as bytes: D5, its split, an observed table with its inputs named
/// and a split with a given report part each read back from their bytes and write those bytes
/// again, D5 with its reference; a field changed is refused
#[test]
fn a_table_and_its_parts_are_kept_as_bytes() -> Result<(), Error> {
    a_table_and_its_parts_are_kept_as_bytes_under(NOTEBOOK)
}

pub fn a_table_and_its_parts_are_kept_as_bytes_under(seed: Seed) -> Result<(), Error> {
    let d5 = from_rule("D5", None)?;
    let (inner, report) = d5_inner_and_fuel_7(&d5)?;
    let given = split_given(&inner.table, &report, seed, MINIMUM)?;
    let three = [([0, 0], 0), ([0, 0], 1), ([2, 1], 2)].map(|(x, y)| (x.map(r).to_vec(), y));
    let observed = from_points(&three_by_two(), &abc(), &three)?;
    let names = ["fuel", "load"].map(String::from);
    let table = d5.bytes();
    assert_eq!(Table::read(&table)?.bytes(), table);
    assert_eq!(text(&Table::read(&table)?.reference), text(&d5.reference));
    let parts = split(&d5, seed, MINIMUM)?.bytes();
    assert_eq!(Split::read(&parts)?.bytes(), parts);
    let kept = observed.bytes(Some(&names))?;
    assert_eq!(Observed::read(&kept)?.bytes(None)?, kept);
    let given = given.bytes();
    assert_eq!(SplitGiven::read(&given)?.bytes(), given);
    let changed = replace_once(&table, b"\nanswers ", b"\nanswerz ");
    assert_eq!(Table::read(&changed).unwrap_err().name(), "OutsideDomain");
    Ok(())
}

/// on every label-permuted twin the unchanged reference scores exactly 0
#[test]
fn the_unchanged_reference_scores_0_on_every_label_twin() -> Result<(), Error> {
    the_unchanged_reference_scores_0_on_every_label_twin_under(NOTEBOOK)
}

pub fn the_unchanged_reference_scores_0_on_every_label_twin_under(seed: Seed) -> Result<(), Error> {
    for t in tables(&RULE_TABLES, seed)? {
        let twin = relabel_twin(&t, None)?;
        assert_eq!(
            agreement_on(&t.reference, &twin.points)?,
            Rational::integer(0)
        );
    }
    Ok(())
}

/// and the reference with its output rows permuted the same way scores exactly 1
#[test]
fn the_permuted_reference_scores_1_on_its_twin() -> Result<(), Error> {
    the_permuted_reference_scores_1_on_its_twin_under(NOTEBOOK)
}

pub fn the_permuted_reference_scores_1_on_its_twin_under(seed: Seed) -> Result<(), Error> {
    for t in tables(&RULE_TABLES, seed)? {
        let twin = relabel_twin(&t, None)?;
        assert_eq!(agreement_on(&twin.reference, &twin.points)?, one());
    }
    Ok(())
}

/// the twin's weights are the same multiset of numbers as the original's
#[test]
fn a_twin_has_the_same_multiset_of_weights() -> Result<(), Error> {
    a_twin_has_the_same_multiset_of_weights_under(NOTEBOOK)
}

pub fn a_twin_has_the_same_multiset_of_weights_under(seed: Seed) -> Result<(), Error> {
    for t in tables(&RULE_TABLES, seed)? {
        assert!(is_invisible(
            &relabel_twin(&t, None)?.reference,
            &t.reference
        ));
    }
    Ok(())
}

/// D5 feature twin (fuel and dist exchanged): the unchanged reference drops to 21.5% (55/256),
/// the column-swapped one stays at 100%
#[test]
fn d5_feature_twin_drops_the_unchanged_reference_to_55_256() -> Result<(), Error> {
    let table = from_rule("D5", None)?;
    let twin = feature_twin(&table, 0, 2)?;
    assert_eq!(
        agreement_on(&table.reference, &twin.points)?,
        Rational::new(55, 256)?
    );
    assert_eq!(agreement_on(&twin.reference, &twin.points)?, one());
    Ok(())
}

/// the 5 tables of 64 points or more (D4, D5, D6, D7, D8) are split with no point in two parts
/// and none left out
#[test]
fn a_split_puts_each_point_in_exactly_one_part() -> Result<(), Error> {
    a_split_puts_each_point_in_exactly_one_part_under(NOTEBOOK)
}

pub fn a_split_puts_each_point_in_exactly_one_part_under(seed: Seed) -> Result<(), Error> {
    for t in tables(&SPLIT, seed)? {
        let p = split(&t, seed, MINIMUM)?;
        assert!(p.split);
        assert_eq!(
            sorted(&[&p.aim, &p.select, &p.report]),
            sorted(&[&t.points])
        );
    }
    Ok(())
}

/// in each of them every class appears in every part, and no part has fewer than 16 points; the
/// parts of D4, D5, D7 and D8 hold 32/16/16, 255/127/130, 49/24/27 and 32/16/17 points
#[test]
fn every_part_holds_every_class_and_at_least_16_points() -> Result<(), Error> {
    every_part_holds_every_class_and_at_least_16_points_under(NOTEBOOK)
}

pub fn every_part_holds_every_class_and_at_least_16_points_under(seed: Seed) -> Result<(), Error> {
    let mut sizes = Vec::new();
    for t in tables(&SPLIT, seed)? {
        let p = split(&t, seed, MINIMUM)?;
        let parts = [&p.aim, &p.select, &p.report];
        assert!(parts.iter().all(|part| part.len() >= 16));
        if !t.classes.is_empty() {
            for part in parts {
                let Points::Classes(points) = part else {
                    unreachable!("a table with classes is split into classes")
                };
                let seen: BTreeSet<usize> = points.iter().map(|(_, y)| *y).collect();
                assert_eq!(seen, (0..t.classes.len()).collect());
            }
        }
        if t.name != "D6" {
            sizes.push(parts.map(Points::len));
        }
    }
    assert_eq!(
        sizes,
        [[32, 16, 16], [255, 127, 130], [49, 24, 27], [32, 16, 17]]
    );
    Ok(())
}

/// the 3 tables under 64 points (D1, D2, D3) are not split: the whole table plays every role
#[test]
fn a_table_under_64_points_plays_every_role_whole() -> Result<(), Error> {
    a_table_under_64_points_plays_every_role_whole_under(NOTEBOOK)
}

pub fn a_table_under_64_points_plays_every_role_whole_under(seed: Seed) -> Result<(), Error> {
    for t in tables(&["D1", "D2", "D3"], seed)? {
        let p = split(&t, seed, MINIMUM)?;
        assert!(!p.split);
        assert!(p.aim == t.points && p.select == t.points && p.report == t.points);
    }
    Ok(())
}

/// a table too small for three parts is refused, not split into an empty part
#[test]
fn a_table_too_small_for_three_parts_is_refused() -> Result<(), Error> {
    a_table_too_small_for_three_parts_is_refused_under(NOTEBOOK)
}

pub fn a_table_too_small_for_three_parts_is_refused_under(seed: Seed) -> Result<(), Error> {
    assert!(
        matches!(
            split(&from_rule("D3", None)?, seed, 1),
            Err(Error::OutsideDomain { .. })
        ),
        "four points were split into three parts"
    );
    Ok(())
}

/// where each part's points lie: on D5, a complete table, every one of the 512 points lies in
/// exactly one part of the split, and the aim part reaches its own share of the domain; the support
/// fold fed the same parts gives the same, and one that keeps the last 100 points gives what the
/// last 100 alone give
#[test]
fn where_each_parts_points_lie() -> Result<(), Error> {
    where_each_parts_points_lie_under(NOTEBOOK)
}

pub fn where_each_parts_points_lie_under(seed: Seed) -> Result<(), Error> {
    let d5 = from_rule("D5", None)?;
    let parts = split(&d5, seed, MINIMUM)?;
    let inputs = |p: &Points| {
        classes(p)
            .iter()
            .map(|(x, _)| x.clone())
            .collect::<Vec<_>>()
    };
    let lists = [
        inputs(&parts.aim),
        inputs(&parts.select),
        inputs(&parts.report),
    ];
    let places = support(&d5.reference, &d5.domain, &lists)?;
    assert_eq!(places.places.len(), 512);
    assert!(places
        .places
        .iter()
        .all(|p| p.counts.iter().sum::<usize>() == 1));
    assert_eq!(places.reached, Rational::new(lists[0].len() as i128, 512)?);
    let fold = |keep| SupportFold::new(d5.reference.clone(), d5.domain.clone(), 3, keep);
    let (mut whole, mut last, mut alone) = (
        fold(Keep::All)?,
        fold("last 100".parse()?)?,
        fold(Keep::All)?,
    );
    for (i, part) in lists.iter().enumerate() {
        whole.add_all(part, i)?;
        last.add_all(part, i)?;
    }
    alone.add_all(&lists[2][lists[2].len() - 100..], 2)?;
    assert_eq!(whole.result()?, places);
    assert_eq!((last.seen(), last.kept()), (512, 100));
    assert_eq!(last.result()?, alone.result()?);
    Ok(())
}
