//! The notebook's checks of NB §3, the vocabulary: one test for each, under the claim it ports.

use fastwsp::ground::edit::apply;
use fastwsp::ground::net::{decide, evaluate, forward, Mode, Network, Outputs};
use fastwsp::ground::num::Rational;
use fastwsp::law::count::Layout;
use fastwsp::law::table::{same_function, tabulate};
use fastwsp::make::build::{
    compile_rules, compile_symmetric, conj, curve, disj, parity, priority, soft_step, step, xor,
    Comparison, Relation, Rule,
};
use fastwsp::Error;

fn r(n: i128) -> Rational {
    Rational::integer(n)
}

/// `m` inputs, each 0 or 1.
fn bits(m: usize) -> Vec<Vec<Rational>> {
    vec![vec![r(0), r(1)]; m]
}

/// The example rule list of NB §3.5, "if f1 >= 3 and f2 >= 2 then 1, else 0", on two features
/// in 0 … 7.
fn example(layout: Layout) -> Result<Network<Rational>, Error> {
    let at_least = |coefficients: [i128; 2], rhs| Comparison {
        coefficients: coefficients.map(r).to_vec(),
        relation: Relation::Ge,
        rhs: r(rhs),
    };
    let rule = Rule {
        comparisons: vec![at_least([1, 0], 3), at_least([0, 1], 2)],
        action: 1,
    };
    compile_rules(&[rule], 0, 2, &states(), layout)
}

/// Two features in 0 … 7: 64 states.
fn states() -> Vec<Vec<Rational>> {
    vec![(0..8).map(r).collect(); 2]
}

/// The example's answer at `x`.
fn the_rule(x: &[Rational]) -> usize {
    usize::from(x[0] >= r(3) && x[1] >= r(2))
}

/// step: relu(x-c+1) - relu(x-c) = [x >= c] for all integers x in -9..9, c in -4..4
#[test]
fn the_step_is_the_indicator_on_integers() -> Result<(), Error> {
    for c in -4..=4 {
        let net = step(&[r(1)], &r(c))?;
        for x in -9..=9 {
            assert_eq!(forward(&net, &[r(x)])?, [r(i128::from(x >= c))]);
        }
    }
    Ok(())
}

/// the step needs integer inputs: halfway between two integers it gives 1/2
#[test]
fn the_step_gives_one_half_between_two_integers() -> Result<(), Error> {
    let half = Rational::new(1, 2)?;
    assert_eq!(
        forward(&step(&[r(1)], &r(0))?, &[r(0).checked_sub(&half)?])?,
        [half]
    );
    Ok(())
}

/// AND and OR of `m` bits are the minimum and the maximum of the bits.
fn and_and_or_are_min_and_max(m: usize) -> Result<(), Error> {
    for (x, out) in tabulate(&conj(m)?, &bits(m))? {
        assert_eq!(out, [*x.iter().min().expect("m bits")]);
    }
    for (x, out) in tabulate(&disj(m)?, &bits(m))? {
        assert_eq!(out, [*x.iter().max().expect("m bits")]);
    }
    Ok(())
}

/// AND of 2 bits = relu(sum - 1); OR of 2 bits = 1 - relu(1 - sum)
#[test]
fn and_and_or_of_2_bits() -> Result<(), Error> {
    and_and_or_are_min_and_max(2)
}

/// AND of 3 bits = relu(sum - 2); OR of 3 bits = 1 - relu(1 - sum)
#[test]
fn and_and_or_of_3_bits() -> Result<(), Error> {
    and_and_or_are_min_and_max(3)
}

/// AND of 4 bits = relu(sum - 3); OR of 4 bits = 1 - relu(1 - sum)
#[test]
fn and_and_or_of_4_bits() -> Result<(), Error> {
    and_and_or_are_min_and_max(4)
}

/// XOR of 2 bits = relu(a+b) - 2 relu(a+b-1): two hidden units
#[test]
fn xor_of_2_bits_has_two_hidden_units() -> Result<(), Error> {
    assert_eq!(xor()?.widths(), [2, 2, 1]);
    for (x, out) in tabulate(&xor()?, &bits(2))? {
        assert_eq!(out, [r(i128::from(x[0] != x[1]))]);
    }
    Ok(())
}

/// Parity of `n` bits, with `n` hidden units, on all `2^n` inputs.
fn parity_of(n: usize) -> Result<(), Error> {
    let net = parity(n)?;
    assert_eq!(net.widths(), [n, n, 1]);
    for (x, out) in tabulate(&net, &bits(n))? {
        let ones = x.iter().filter(|v| **v == r(1)).count();
        assert_eq!(out, [r(i128::from(ones % 2 == 1))]);
    }
    Ok(())
}

/// parity of 2 bits with 2 hidden units, on all 4 inputs
#[test]
fn parity_of_2_bits() -> Result<(), Error> {
    parity_of(2)
}

/// parity of 4 bits with 4 hidden units, on all 16 inputs
#[test]
fn parity_of_4_bits() -> Result<(), Error> {
    parity_of(4)
}

/// parity of 6 bits with 6 hidden units, on all 64 inputs
#[test]
fn parity_of_6_bits() -> Result<(), Error> {
    parity_of(6)
}

/// parity of 8 bits with 8 hidden units, on all 256 inputs
#[test]
fn parity_of_8_bits() -> Result<(), Error> {
    parity_of(8)
}

/// any function of the number of 1 bits compiles as parity does, with n hidden units: on 5 bits,
/// exactly two, at least three and parity itself, each right on all 32 inputs, the last the same
/// function as parity(5)
#[test]
fn any_function_of_the_count_of_ones_compiles_as_parity_does() -> Result<(), Error> {
    for values in [[0, 0, 1, 0, 0, 0], [0, 0, 0, 1, 1, 1], [0, 1, 0, 1, 0, 1]] {
        let net = compile_symmetric(&values.map(r))?;
        assert_eq!(net.widths(), [5, 5, 1]);
        for (x, out) in tabulate(&net, &bits(5))? {
            let ones = x.iter().filter(|&&v| v == r(1)).count();
            assert_eq!(out, [r(values[ones])]);
        }
    }
    let parity5 = compile_symmetric(&[0, 1, 0, 1, 0, 1].map(r))?;
    assert!(same_function(&parity5, &parity(5)?, &bits(5))?);
    Ok(())
}

/// priority: rule i of r, counted from 1, weighs 2^(r-i+1); that exceeds all later weights
/// together plus the default's 1, for r up to 12
#[test]
fn each_priority_weight_outweighs_all_later_ones_and_the_default() -> Result<(), Error> {
    for rules in 1..=12usize {
        let weights = priority(rules)?;
        let expected: Vec<u128> = (1..=rules).map(|i| 1 << (rules - i + 1)).collect();
        assert_eq!(weights, expected);
        for i in 0..rules {
            assert!(weights[i] > weights[i + 1..].iter().sum::<u128>() + 1);
        }
    }
    Ok(())
}

/// tanh as a soft step: at distance m from the threshold with gain g, the miss 1 - tanh(g m) is
/// at most 2 exp(-2 g m)
#[test]
fn the_soft_steps_miss_is_at_most_2_exp_minus_2_g_m() -> Result<(), Error> {
    for g in [1, 4, 16] {
        let net = soft_step(&r(0), &r(g))?;
        for m in 0..=12 {
            let Outputs::Float(out) = evaluate(&net, &[Rational::new(m, 4)?], Mode::Float)? else {
                unreachable!("float mode gives floats")
            };
            let bound = std::f64::consts::E.powf((-2 * g * m) as f64 / 4.0);
            assert!(1.0 - out[0] <= 2.0 * bound + 1e-15);
        }
    }
    Ok(())
}

/// hinges: 4 segments through x^2 on [0,1] err by exactly h^2/4 = 1/64 at worst, the bound
/// (h^2/8) max|f''|
#[test]
fn four_hinges_through_x_squared_err_by_exactly_1_64() -> Result<(), Error> {
    let square = |x: Rational| x.checked_mul(&x);
    let knots = (0..=4)
        .map(|i| Ok((Rational::new(i, 4)?, square(Rational::new(i, 4)?)?)))
        .collect::<Result<Vec<_>, Error>>()?;
    let net = curve(&knots)?;
    let mut worst = r(0);
    for j in 0..=64 {
        let x = Rational::new(j, 64)?;
        let miss = forward(&net, &[x])?[0]
            .checked_sub(&square(x)?)?
            .checked_abs()?;
        worst = worst.max(miss);
    }
    assert_eq!(worst, Rational::new(1, 64)?);
    Ok(())
}

/// the rule 'if f1 >= 3 and f2 >= 2' compiles to 4 units, then 1 unit, as Gross counts
#[test]
fn the_example_rule_compiles_to_4_units_then_1() -> Result<(), Error> {
    assert_eq!(example(Layout::Weighted)?.widths(), [2, 4, 1, 2]);
    Ok(())
}

/// and the compiled network equals the rule on all 64 states of two features in 0..7
#[test]
fn the_compiled_rule_is_the_rule_on_all_64_states() -> Result<(), Error> {
    let net = example(Layout::Weighted)?;
    for (x, _) in tabulate(&net, &states())? {
        assert_eq!(decide(&net, &x)?, the_rule(&x));
    }
    Ok(())
}

/// with weights 2^(r-i), one step lower, the last rule only ties with the default and loses: the
/// example then answers the default on all 64 states
#[test]
fn weights_one_step_lower_lose_every_tie_to_the_default() -> Result<(), Error> {
    let lower = apply(&example(Layout::Weighted)?, "L3.W[1, 0] *= 1/2")?;
    for (x, _) in tabulate(&lower, &states())? {
        assert_eq!(decide(&lower, &x)?, 0);
    }
    Ok(())
}

/// compiled with a priority layer instead of priority weights, it has one more layer and is still
/// the rule on all 64 states
#[test]
fn a_priority_layer_adds_a_layer_and_keeps_the_rule() -> Result<(), Error> {
    let net = example(Layout::Layered)?;
    assert_eq!(net.widths(), [2, 4, 1, 1, 2]);
    for (x, _) in tabulate(&net, &states())? {
        assert_eq!(decide(&net, &x)?, the_rule(&x));
    }
    Ok(())
}
