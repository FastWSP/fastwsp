//! The notebook's checks of NB §4, the datasets: one test for each, under the claim it ports.
//!
//! A check that draws from a seed is a public function of the seed, `…_under`: its test runs it
//! under the notebook's seed, and `seeds.rs` under seeds 0 … 99.

use fastwsp::ground::net::{Mode, Network};
use fastwsp::ground::num::Rational;
use fastwsp::ground::seed::Seed;
use fastwsp::ground::text::parse;
use fastwsp::law::count::{compiled_size, params, Layout};
use fastwsp::law::table::{agreement, majority_floor, score, tabulate};
use fastwsp::make::build::compile_rules;
use fastwsp::make::data::{
    check_every_draw, feature_twin, from_rule, relabel_twin, split, Points, Table, MINIMUM,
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
