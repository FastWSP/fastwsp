//! The notebook's checks of NB §13, reading: one test for each, under the claim it ports.
//!
//! A check that draws from a seed is a public function of the seed, `…_under`: its test runs it
//! under the seeds the notebook uses, and `seeds.rs` under seeds 0 … 99.

use fastwsp::ground::net::Network;
use fastwsp::ground::num::Rational;
use fastwsp::ground::seed::Seed;
use fastwsp::know::read::{by_position, by_structure, grade, RuleList};
use fastwsp::law::sym::symmetric_copy;
use fastwsp::law::table::same_function;
use fastwsp::make::build::{Comparison, Relation, Rule};
use fastwsp::make::data::{from_rule, relabel_twin, Points, Table};
use fastwsp::make::fault::{plant, Fault};
use fastwsp::Error;

/// The seed the notebook's checks use.
const NOTEBOOK: Seed = Seed(20_261_204);

/// The six rule tables the compiler builds.
const COMPILED: [&str; 6] = ["D1", "D2", "D3", "D5", "D6", "D7"];

fn compiled(seed: Seed) -> Result<Vec<Table>, Error> {
    COMPILED.iter().map(|n| from_rule(n, Some(seed))).collect()
}

fn default(t: &Table) -> usize {
    t.default.expect("a rule table has a default")
}

/// The rule list a table was compiled from, as a reading.
fn specification(t: &Table) -> Result<RuleList, Error> {
    RuleList::from_rules(&t.rules, default(t), t.features.len(), t.classes.len())
}

fn d5() -> Result<Network<Rational>, Error> {
    Ok(from_rule("D5", None)?.reference)
}

/// each of the six rule lists comes back exactly from its program text
#[test]
fn each_rule_list_comes_back_exactly_from_its_text() -> Result<(), Error> {
    each_rule_list_comes_back_exactly_from_its_text_under(NOTEBOOK)
}

pub fn each_rule_list_comes_back_exactly_from_its_text_under(seed: Seed) -> Result<(), Error> {
    let tables = compiled(seed)?;
    let mut texts = Vec::new();
    for t in &tables {
        let text = specification(t)?.to_string();
        let back = RuleList::parse(&text, t.features.len(), t.classes.len())?;
        assert_eq!(back.rules(), t.rules.as_slice());
        texts.push(text);
    }
    assert_eq!(
        texts[3],
        "if x0 < 2: 1\nelif x1 >= 1 and x0 - x2 >= 1: 2\nelif x1 >= 1: 1\nelse: 0"
    );
    Ok(())
}

/// '<=', '>' and '==' are read as the two basic comparisons: x0 <= 12 is x0 < 13, x0 > 3 is
/// x0 >= 4, x0 == 5 is x0 >= 5 and x0 < 6
#[test]
fn le_gt_and_eq_are_read_as_the_two_basic_comparisons() -> Result<(), Error> {
    let reading = RuleList::parse("if x0 <= 12 and x0 > 3 and x0 == 5: 1\nelse: 0", 1, 2)?;
    let basic = |relation, rhs| Comparison {
        coefficients: vec![Rational::integer(1)],
        relation,
        rhs: Rational::integer(rhs),
    };
    assert_eq!(
        reading.rules()[0].comparisons,
        [
            basic(Relation::Lt, 13),
            basic(Relation::Ge, 4),
            basic(Relation::Ge, 5),
            basic(Relation::Lt, 6)
        ]
    );
    Ok(())
}

/// 9 texts that are not rule lists of this form are refused, among them a product of inputs, an
/// 'or' and a call
#[test]
fn nine_texts_that_are_not_rule_lists_are_refused() -> Result<(), Error> {
    let texts = [
        "",
        "if x0 >= 1: 1",
        "elif x0 >= 1: 1\nelse: 0",
        "if x0 >= 1: 1\nelse: 9",
        "if x7 >= 1: 1\nelse: 0",
        "if x0 >= 1.5: 1\nelse: 0",
        "if x0 * x0 >= 1: 1\nelse: 0",
        "if x0 >= 1 or x0 < 0: 1\nelse: 0",
        "if __import__('os') >= 1: 1\nelse: 0",
    ];
    for text in texts {
        assert!(
            matches!(RuleList::parse(text, 1, 2), Err(Error::GrammarError { .. })),
            "accepted as a rule list: {text:?}"
        );
    }
    Ok(())
}

/// each rule list agrees with its reference network on the whole table, with 1, 2, 2, 4, 3 and 2
/// comparisons
#[test]
fn each_rule_list_agrees_with_its_reference() -> Result<(), Error> {
    each_rule_list_agrees_with_its_reference_under(NOTEBOOK)
}

pub fn each_rule_list_agrees_with_its_reference_under(seed: Seed) -> Result<(), Error> {
    let grades = compiled(seed)?
        .iter()
        .map(|t| grade(&specification(t)?, &t.reference, &t.domain))
        .collect::<Result<Vec<_>, Error>>()?;
    let one = Rational::ONE;
    assert_eq!(
        grades,
        [(one, 1), (one, 2), (one, 2), (one, 4), (one, 3), (one, 2)]
    );
    Ok(())
}

/// a lookup table of D7 agrees with the network as fully as the rule does; only its size tells
/// them apart: 360 comparisons against 2
#[test]
fn a_lookup_table_of_d7_differs_from_the_rule_only_in_size() -> Result<(), Error> {
    let d7 = from_rule("D7", None)?;
    let Points::Classes(points) = &d7.points else {
        unreachable!("D7 has classes")
    };
    let lookup = RuleList::lookup(points, default(&d7), 2, 3)?;
    assert_eq!(
        grade(&lookup, &d7.reference, &d7.domain)?,
        (Rational::ONE, 360)
    );
    assert_eq!(
        grade(&specification(&d7)?, &d7.reference, &d7.domain)?,
        (Rational::ONE, 2)
    );
    Ok(())
}

/// the structure reader returns, from the weights alone, the rule list each of the six reference
/// networks was compiled from
#[test]
fn the_structure_reader_returns_each_compiled_rule_list() -> Result<(), Error> {
    the_structure_reader_returns_each_compiled_rule_list_under(NOTEBOOK)
}

pub fn the_structure_reader_returns_each_compiled_rule_list_under(seed: Seed) -> Result<(), Error> {
    for t in compiled(seed)? {
        assert_eq!(by_structure(&t.reference)?, Some(specification(&t)?));
    }
    Ok(())
}

/// each symmetric copy has other weights and the same outputs on its whole table
#[test]
fn each_symmetric_copy_has_other_weights_and_the_same_outputs() -> Result<(), Error> {
    each_symmetric_copy_has_other_weights_and_the_same_outputs_under(NOTEBOOK)
}

pub fn each_symmetric_copy_has_other_weights_and_the_same_outputs_under(
    seed: Seed,
) -> Result<(), Error> {
    for t in compiled(seed)? {
        let copy = symmetric_copy(&t.reference, seed)?;
        assert!(copy != t.reference);
        assert!(same_function(&copy, &t.reference, &t.domain)?);
    }
    Ok(())
}

/// the structure reader gives the same reading for every copy; the position reader reads the six
/// originals and none of the six copies
#[test]
fn only_the_structure_reader_reads_every_copy() -> Result<(), Error> {
    only_the_structure_reader_reads_every_copy_under(NOTEBOOK)
}

pub fn only_the_structure_reader_reads_every_copy_under(seed: Seed) -> Result<(), Error> {
    for t in compiled(seed)? {
        let rules = Some(specification(&t)?);
        let copy = symmetric_copy(&t.reference, seed)?;
        assert_eq!(by_structure(&copy)?, rules);
        assert_eq!(by_position(&t.reference), rules);
        assert_ne!(by_position(&copy), rules);
    }
    Ok(())
}

/// read from the relabelled twin's network, the rule list is the same with its outputs shifted, as
/// the twin's task is
#[test]
fn the_twins_reading_is_the_rule_list_with_outputs_shifted() -> Result<(), Error> {
    the_twins_reading_is_the_rule_list_with_outputs_shifted_under(NOTEBOOK)
}

pub fn the_twins_reading_is_the_rule_list_with_outputs_shifted_under(
    seed: Seed,
) -> Result<(), Error> {
    for t in compiled(seed)? {
        let k = t.classes.len();
        let rules: Vec<Rule> = t
            .rules
            .iter()
            .map(|r| Rule {
                comparisons: r.comparisons.clone(),
                action: (r.action + 1) % k,
            })
            .collect();
        let shifted = RuleList::from_rules(&rules, (default(&t) + 1) % k, t.features.len(), k)?;
        let twin = relabel_twin(&t, None)?;
        assert_eq!(by_structure(&twin.reference)?, Some(shifted));
    }
    Ok(())
}

/// the two visible faults break the form: the reader finds no rule list. The two invisible ones
/// keep it: the reader finds a valid rule list that differs from the specification in the planted
/// way, outputs 1 and 2 exchanged, or inputs x0 and x2 exchanged
#[test]
fn the_reader_finds_each_invisible_fault_and_no_visible_one() -> Result<(), Error> {
    let d5 = d5()?;
    assert_eq!(
        by_structure(&plant(&d5, Fault::HotUnit { unit: 3 })?)?,
        None
    );
    assert_eq!(
        by_structure(&plant(&d5, Fault::OutputBias { row: 0 })?)?,
        None
    );
    assert_eq!(
        by_structure(&plant(&d5, Fault::SwappedOutputs { rows: (1, 2) })?)?,
        Some(RuleList::parse(
            "if x0 < 2: 2\nelif x1 >= 1 and x0 - x2 >= 1: 1\nelif x1 >= 1: 2\nelse: 0",
            3,
            3
        )?)
    );
    assert_eq!(
        by_structure(&plant(&d5, Fault::MirroredInputs { columns: (0, 2) })?)?,
        Some(RuleList::parse(
            "if x2 < 2: 1\nelif x1 >= 1 and -x0 + x2 >= 1: 2\nelif x1 >= 1: 1\nelse: 0",
            3,
            3
        )?)
    );
    Ok(())
}

/// and each of those two readings agrees with the faulty network it was read from on all 512
/// states
#[test]
fn each_reading_of_an_invisible_fault_agrees_with_its_network() -> Result<(), Error> {
    let table = from_rule("D5", None)?;
    for fault in [
        Fault::SwappedOutputs { rows: (1, 2) },
        Fault::MirroredInputs { columns: (0, 2) },
    ] {
        let faulty = plant(&table.reference, fault)?;
        let reading = by_structure(&faulty)?.expect("an invisible fault keeps the form");
        assert_eq!(grade(&reading, &faulty, &table.domain)?.0, Rational::ONE);
    }
    Ok(())
}

/// from 20 networks with random weights the reader returns no rule list
#[test]
fn the_reader_finds_no_rule_list_in_random_weights() -> Result<(), Error> {
    (0..20).try_for_each(|s| the_reader_finds_no_rule_list_in_random_weights_under(Seed(s)))
}

pub fn the_reader_finds_no_rule_list_in_random_weights_under(seed: Seed) -> Result<(), Error> {
    let net = Network::random(&[3, 6, 3, 3], seed, None, None, None)?;
    assert_eq!(by_structure(&net)?, None);
    Ok(())
}
