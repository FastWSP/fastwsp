//! The notebook's checks of NB §10, the text: one test for each, under the claim it ports.
//!
//! A check that draws from a seed is a public function of the seed, `…_under`: its test runs it
//! under the notebook's seed, and `seeds.rs` under seeds 0 … 99.

use fastwsp::ground::edit::{apply, diff};
use fastwsp::ground::net::Network;
use fastwsp::ground::num::Rational;
use fastwsp::ground::seed::Seed;
use fastwsp::ground::text::{length, parse, render, Digits, Layout};
use fastwsp::law::count::edit_size;
use fastwsp::make::data::from_rule;
use fastwsp::make::fault::{plant, Fault};
use fastwsp::Error;

/// The seed the notebook's checks use.
const NOTEBOOK: Seed = Seed(20_261_204);

/// The eight tables.
const TABLES: [&str; 8] = ["D1", "D2", "D3", "D4", "D5", "D6", "D7", "D8"];

fn d5() -> Result<Network<Rational>, Error> {
    Ok(from_rule("D5", None)?.reference)
}

/// The four faults of NB §5.1, planted in `net`.
fn the_four_faults(net: &Network<Rational>) -> Result<Vec<Network<Rational>>, Error> {
    [
        Fault::HotUnit { unit: 3 },
        Fault::OutputBias { row: 0 },
        Fault::SwappedOutputs { rows: (1, 2) },
        Fault::MirroredInputs { columns: (0, 2) },
    ]
    .into_iter()
    .map(|f| plant(net, f))
    .collect()
}

/// A random 3-4-2 network whose weights are sevenths, none of them zero.
fn sevenths(seed: Seed) -> Result<Network<Rational>, Error> {
    let numerators = [-6, -5, -4, -3, -2, -1, 1, 2, 3, 4, 5, 6];
    Network::random(&[3, 4, 2], seed, Some(&numerators), Some(&[7]), None)
}

/// The lines a refusal names, each with its reason; it fails when `result` is not a
/// `GrammarError`.
fn refused_lines<T>(result: Result<T, Error>, what: &str) -> Vec<(usize, String)> {
    match result {
        Err(Error::GrammarError { errors }) => errors,
        _ => panic!("{what}"),
    }
}

/// each of 13 networks (8 references, 4 faulty, 1 random with sevenths) comes back exactly from its
/// text, dense and sparse
#[test]
fn thirteen_networks_come_back_exactly_from_their_text() -> Result<(), Error> {
    thirteen_networks_come_back_exactly_from_their_text_under(NOTEBOOK)
}

pub fn thirteen_networks_come_back_exactly_from_their_text_under(seed: Seed) -> Result<(), Error> {
    let mut networks = TABLES
        .iter()
        .map(|name| Ok(from_rule(name, Some(seed))?.reference))
        .collect::<Result<Vec<_>, Error>>()?;
    let faults = the_four_faults(&networks[4])?;
    networks.extend(faults);
    networks.push(sevenths(seed)?);
    assert_eq!(networks.len(), 13);
    for net in &networks {
        for layout in [Layout::Dense, Layout::Sparse] {
            assert_eq!(&parse(&render(net, layout, Digits::Exact))?, net);
        }
    }
    Ok(())
}

/// the statement 'L3.b[0] -= 3' repairs the output-bias fault
#[test]
fn one_statement_repairs_the_output_bias_fault() -> Result<(), Error> {
    let net = d5()?;
    let shifted = plant(&net, Fault::OutputBias { row: 0 })?;
    assert_eq!(apply(&shifted, "L3.b[0] -= 3")?, net);
    Ok(())
}

/// for each of the four faults the difference to the healthy network, written as a program,
/// repairs it, with one statement for each weight that differs: 2, 1, 6 and 8 statements
#[test]
fn the_difference_as_a_program_repairs_each_fault() -> Result<(), Error> {
    let net = d5()?;
    let mut lengths = Vec::new();
    for fault in the_four_faults(&net)? {
        let program = diff(&fault, &net)?;
        assert_eq!(apply(&fault, &program)?, net);
        assert_eq!(program.len(), edit_size(&fault, &net)?);
        lengths.push(program.len());
    }
    assert_eq!(lengths, [2, 1, 6, 8]);
    Ok(())
}

/// two range statements undo the hot unit: its row and its bias multiplied by 1/20
#[test]
fn two_range_statements_undo_the_hot_unit() -> Result<(), Error> {
    let net = d5()?;
    let hot = plant(&net, Fault::HotUnit { unit: 3 })?;
    assert_eq!(apply(&hot, "L1.W[3, :] *= 1/20\nL1.b[3] *= 1/20")?, net);
    Ok(())
}

/// each of these 10 lines is refused with a reason, and none of them stops the reader
#[test]
fn ten_malformed_lines_are_each_refused_with_a_reason() -> Result<(), Error> {
    let lines = [
        "L9.b[0] = 1",
        "L3.b[7] = 1",
        "L1.W[0, 0:2] = [1, 2, 3]",
        "L1.W[0] = 1",
        "L1.b[0] = nan",
        "L1.b[0] = 1e9",
        "L1.b[0] = 1/0",
        "L1.b[0] := 1",
        "L1.W[2:2, 0] = 1",
        "import os",
    ];
    let errors = refused_lines(
        apply(&d5()?, lines.join("\n").as_str()),
        "malformed lines were accepted",
    );
    assert_eq!(
        errors.iter().map(|(n, _)| *n).collect::<Vec<_>>(),
        (1..=10).collect::<Vec<_>>()
    );
    assert!(errors.iter().all(|(_, reason)| !reason.is_empty()));
    Ok(())
}

/// one bad line refuses the whole program: the good line before it is not applied
#[test]
fn one_bad_line_refuses_the_whole_program() -> Result<(), Error> {
    let errors = refused_lines(
        apply(&d5()?, "L3.b[0] = 5\nthis is not a statement"),
        "a program with an unreadable line was applied",
    );
    assert_eq!(errors.iter().map(|(n, _)| *n).collect::<Vec<_>>(), [2]);
    Ok(())
}

/// one value too many in a matrix is a count error found while reading: '19 values for 18 places'
#[test]
fn one_value_too_many_is_a_count_error() -> Result<(), Error> {
    let one_more = render(&d5()?, Layout::Dense, Digits::Exact).replacen(
        "L2.W[:, :] = [",
        "L2.W[:, :] = [0, ",
        1,
    );
    let errors = refused_lines(
        parse(&one_more),
        "a matrix with one value too many was read",
    );
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].0, 4);
    assert!(errors[0].1.contains("19 values for 18 places"));
    Ok(())
}

/// written with 3 decimals the network of sevenths comes back with every weight changed, by at
/// most 0.0005
#[test]
fn three_decimals_change_every_seventh_by_at_most_0_0005() -> Result<(), Error> {
    three_decimals_change_every_seventh_by_at_most_0_0005_under(NOTEBOOK)
}

pub fn three_decimals_change_every_seventh_by_at_most_0_0005_under(
    seed: Seed,
) -> Result<(), Error> {
    let net = sevenths(seed)?;
    let back = parse(&render(&net, Layout::Dense, Digits::Fixed(3)))?;
    let most = Rational::new(1, 2000)?;
    for (a, b) in back.weights().iter().zip(net.weights()) {
        let moved = a.checked_sub(&b)?.checked_abs()?;
        assert!(Rational::ZERO < moved && moved <= most);
    }
    Ok(())
}

/// for every reference network the dense text is the shorter one: a statement for each non-zero
/// weight costs more than it saves (D5: 286 characters against 409)
#[test]
fn the_dense_text_of_every_reference_is_the_shorter() -> Result<(), Error> {
    the_dense_text_of_every_reference_is_the_shorter_under(NOTEBOOK)
}

pub fn the_dense_text_of_every_reference_is_the_shorter_under(seed: Seed) -> Result<(), Error> {
    let mut lengths = Vec::new();
    for name in TABLES {
        let net = from_rule(name, Some(seed))?.reference;
        let dense = length(&net, Layout::Dense, Digits::Exact);
        let sparse = length(&net, Layout::Sparse, Digits::Exact);
        assert!(dense < sparse);
        lengths.push((dense, sparse));
    }
    assert_eq!(lengths[4], (286, 409));
    Ok(())
}
