//! The notebook's checks of NB §7, the gates: one test for each, under the claim it ports.
//!
//! The gates read a candidate as it was written. Where the notebook hands them plain Python
//! lists, a test builds the [`Candidate`] those lists read as.

use fastwsp::ground::edit::apply;
use fastwsp::ground::gate::{check, spot_check, Candidate, Gate, Stated, Value, Written};
use fastwsp::ground::net::{decide, forward, Mode, Network};
use fastwsp::ground::num::Rational;
use fastwsp::law::count::{edit_share, edit_size, params, Layout};
use fastwsp::law::table::agreement;
use fastwsp::make::build::{compile_rules, priority, Comparison, Relation, Rule};
use fastwsp::make::data::{from_rule, from_rules, Points};
use fastwsp::make::fault::{plant, Fault};
use fastwsp::make::grow::add_silent_unit;
use fastwsp::Error;

fn r(n: i128) -> Rational {
    Rational::integer(n)
}

fn d5() -> Result<Network<Rational>, Error> {
    Ok(from_rule("D5", None)?.reference)
}

/// D5's reference as written layers, to be changed by hand.
fn d5_written() -> Result<Vec<Written>, Error> {
    let Candidate::Layers(layers) = Candidate::from(&d5()?) else {
        unreachable!("a network reads as layers")
    };
    Ok(layers)
}

/// The gates D5's three inputs and three outputs ask for, with D5's 57 weights.
fn d5_gates(candidate: &Candidate) -> Vec<Gate> {
    check(candidate, 3, 3, 57)
}

/// The list of NB §7.2: rule `i` of `count`, counted from 0, is `x >= count - i`, and answers
/// 1 or 2 by turns; the default is 0.
fn countdown(count: i128) -> Vec<Rule> {
    (0..count)
        .map(|i| Rule {
            comparisons: vec![Comparison {
                coefficients: vec![r(1)],
                relation: Relation::Ge,
                rhs: r(count - i),
            }],
            action: 1 + (i % 2) as usize,
        })
        .collect()
}

/// One input in 0 … `n` - 1.
fn up_to(n: i128) -> Vec<Vec<Rational>> {
    vec![(0..n).map(r).collect()]
}

/// The network answers the rule list right on every point of `domain`.
fn right_on_every_point(
    net: &Network<Rational>,
    rules: &[Rule],
    domain: &[Vec<Rational>],
) -> Result<bool, Error> {
    let Points::Classes(points) = from_rules(rules, 0, 3, domain)?.points else {
        unreachable!("a rule list has classes")
    };
    Ok(agreement(net, &points, Mode::Exact)? == r(1))
}

/// the reference network passes every gate
#[test]
fn the_reference_passes_every_gate() -> Result<(), Error> {
    assert_eq!(d5_gates(&Candidate::from(&d5()?)), []);
    Ok(())
}

/// a matrix with one row too many fails the shape gate
#[test]
fn a_matrix_with_one_row_too_many_fails_the_shape_gate() -> Result<(), Error> {
    let mut layers = d5_written()?;
    let first = layers[1].w[0].clone();
    layers[1].w.push(first);
    assert_eq!(d5_gates(&Candidate::Layers(layers)), [Gate::Shape]);
    Ok(())
}

/// a weight of 10^7 fails the bound |v| <= 10^6
#[test]
fn a_weight_of_10_7_fails_the_bound() -> Result<(), Error> {
    let huge = apply(&d5()?, "L1.W[0, 0] = 10000000")?;
    assert_eq!(d5_gates(&Candidate::from(&huge)), [Gate::Bound]);
    Ok(())
}

/// a weight that is not a number fails the finite gate
#[test]
fn a_weight_that_is_not_a_number_fails_the_finite_gate() -> Result<(), Error> {
    let mut layers = d5_written()?;
    layers[0].w[0][0] = Value::Float(f64::NAN);
    assert_eq!(d5_gates(&Candidate::Layers(layers)), [Gate::Finite]);
    Ok(())
}

/// a grown network fails the parameter budget until the budget is raised
#[test]
fn a_grown_network_fails_the_budget_until_it_is_raised() -> Result<(), Error> {
    let incoming = [1, -2, 3, 0, -1, 2].map(r);
    let wider = Candidate::from(&add_silent_unit(&d5()?, "L2", &incoming, &r(-3))?);
    assert_eq!(check(&wider, 3, 3, 57), [Gate::Size]);
    assert_eq!(check(&wider, 3, 3, 67), []);
    Ok(())
}

/// the shape gate answers 'shape' for a ragged matrix, an empty layer, a wrong activation name or
/// a value that is not a number; it never fails itself
#[test]
fn the_shape_gate_answers_shape_for_what_is_not_a_network() -> Result<(), Error> {
    let mut ragged = d5_written()?;
    ragged[1].w[0].pop();
    assert_eq!(d5_gates(&Candidate::Layers(ragged)), [Gate::Shape]);
    let layer = |w: Vec<Vec<Value>>, b: Vec<Value>, act: &str| Written {
        w,
        b,
        act: act.into(),
    };
    let exact = |n: i128| Value::Exact(r(n));
    // As the notebook's seven read: None; []; [()]; [([], [], "relu")]; "not a network";
    // [([[1, 1, 1]], [0], "sigmoid")]; [([["1", 2, 3]], [0], "linear")].
    let broken = [
        Candidate::Unreadable,
        Candidate::Layers(vec![]),
        Candidate::Unreadable,
        Candidate::Layers(vec![layer(vec![], vec![], "relu")]),
        Candidate::read("not a network"),
        Candidate::Layers(vec![layer(
            vec![vec![exact(1), exact(1), exact(1)]],
            vec![exact(0)],
            "sigmoid",
        )]),
        Candidate::Layers(vec![layer(
            vec![vec![Value::Other, exact(2), exact(3)]],
            vec![exact(0)],
            "linear",
        )]),
    ];
    for candidate in &broken {
        assert_eq!(check(candidate, 3, 1, 57), [Gate::Shape]);
    }
    Ok(())
}

/// priority weights reach 2^r: a list of 19 rules passes the bound 10^6 (2^19 = 524,288), a list
/// of 20 does not (2^20 = 1,048,576), though both are right
#[test]
fn priority_weights_pass_the_bound_for_19_rules_and_not_for_20() -> Result<(), Error> {
    let domain = up_to(22);
    let (r19, r20) = (countdown(19), countdown(20));
    let w19 = compile_rules(&r19, 0, 3, &domain, Layout::Weighted)?;
    let w20 = compile_rules(&r20, 0, 3, &domain, Layout::Weighted)?;
    let largest = |n| -> Result<u128, Error> { Ok(priority(n)?.into_iter().max().unwrap_or(0)) };
    assert_eq!((largest(19)?, largest(20)?), (524_288, 1_048_576));
    assert_eq!(check(&Candidate::from(&w19), 1, 3, 1_000_000_000), []);
    assert_eq!(
        check(&Candidate::from(&w20), 1, 3, 1_000_000_000),
        [Gate::Bound]
    );
    assert!(right_on_every_point(&w19, &r19, &domain)?);
    assert!(right_on_every_point(&w20, &r20, &domain)?);
    Ok(())
}

/// with the priority layer no weight after the first layer exceeds 1 in absolute value, for 20
/// rules and for 40, and both networks are right and within the bound
#[test]
fn a_priority_layer_keeps_every_later_weight_within_1() -> Result<(), Error> {
    let domain = up_to(42);
    for count in [20, 40] {
        let rules = countdown(count);
        let net = compile_rules(&rules, 0, 3, &domain, Layout::Layered)?;
        assert_eq!(check(&Candidate::from(&net), 1, 3, 1_000_000_000), []);
        assert!(right_on_every_point(&net, &rules, &domain)?);
        let mut largest = r(0);
        for name in ["L2", "L3", "L4"] {
            for v in net.weights_of(Some(name))? {
                largest = largest.max(v.checked_abs()?);
            }
        }
        assert_eq!(largest, r(1));
    }
    Ok(())
}

/// one edit statement repairs the output-bias fault: 1 of 57 weights, 1.8%
#[test]
fn one_edit_statement_repairs_the_output_bias_fault() -> Result<(), Error> {
    let net = d5()?;
    let shifted = plant(&net, Fault::OutputBias { row: 0 })?;
    assert_eq!(apply(&shifted, "L3.b[0] -= 3")?, net);
    let weights: Vec<u64> = net.widths().iter().map(|&w| w as u64).collect();
    assert_eq!(edit_size(&shifted, &net)?, 1);
    assert_eq!(edit_share(1, params(&weights)?)?, Rational::new(1, 57)?);
    Ok(())
}

/// the programmer's own check before any call: stating D5's decision at the 8 corners of its
/// domain, the healthy network passes and each of the four faults fails, at corners 6 and 7, 6 and
/// 7, six corners and four; stating the outputs instead catches the output-bias fault at every
/// corner
#[test]
fn the_programmers_own_check_catches_each_fault_at_the_corners() -> Result<(), Error> {
    let d5 = d5()?;
    let corners: Vec<Vec<Rational>> = (0..8)
        .map(|i| [i / 4, i / 2 % 2, i % 2].map(|b| r(7 * b)).to_vec())
        .collect();
    let faults = [
        Fault::HotUnit { unit: 3 },
        Fault::OutputBias { row: 0 },
        Fault::SwappedOutputs { rows: (1, 2) },
        Fault::MirroredInputs { columns: (0, 2) },
    ]
    .map(|f| plant(&d5, f));
    let stated = corners
        .iter()
        .map(|x| Ok((x.clone(), Stated::Decision(decide(&d5, x)?))))
        .collect::<Result<Vec<_>, Error>>()?;
    assert!(spot_check(&d5, &stated)?.is_empty());
    let caught = faults
        .iter()
        .map(|f| spot_check(f.as_ref().map_err(Clone::clone)?, &stated))
        .collect::<Result<Vec<_>, Error>>()?;
    assert_eq!(
        caught,
        [
            vec![6, 7],
            vec![6, 7],
            vec![0, 1, 2, 3, 6, 7],
            vec![1, 3, 4, 6]
        ]
    );
    let outputs = corners
        .iter()
        .map(|x| Ok((x.clone(), Stated::Outputs(forward(&d5, x)?))))
        .collect::<Result<Vec<_>, Error>>()?;
    assert!(spot_check(&d5, &outputs)?.is_empty());
    let bias = faults[1].as_ref().map_err(Clone::clone)?;
    assert_eq!(spot_check(bias, &outputs)?, (0..8).collect::<Vec<_>>());
    Ok(())
}
