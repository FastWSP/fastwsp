//! Every variant of `Error` is returned by a public function of the crate (L5).
//!
//! Each variant has a refusal here: a public function handed what it cannot take. Its test holds
//! the refusal to the exact error, fields included, and the last test holds the refusals to
//! `Error::NAMES`, so a variant that no public function is shown to return fails it.

use fastwsp::ground::gate::Candidate;
use fastwsp::ground::net::{forward, Mode, Network};
use fastwsp::ground::num::Rational;
use fastwsp::ground::seed::Seed;
use fastwsp::ground::text::parse;
use fastwsp::make::data::{from_rule, split, MINIMUM};
use fastwsp::measure::oracle::{Budget, Host};
use fastwsp::Error;

/// A refusal: the error a public function returns, or the error that kept it from being reached.
type Refusal = fn() -> Result<Error, Error>;

/// The error `result` is refused with; a result that is not refused fails the test.
fn refused<T>(result: Result<T, Error>) -> Error {
    result.err().expect("it was not refused")
}

/// D5's reference, and a host for D5 with a budget of 1 call on the aim part.
fn d5_host() -> Result<(Network<Rational>, Host), Error> {
    let table = from_rule("D5", None)?;
    let parts = split(&table, Seed(0), MINIMUM)?;
    let host = Host::new(&table, parts, Budget(1), None, Mode::Exact, None, None)?;
    Ok((table.reference, host))
}

/// `text::parse` of a text with two unreadable lines: a matrix with a value too many, and a bias
/// that is not a number.
fn grammar_error() -> Result<Error, Error> {
    Ok(refused(parse(
        "arch 1-1 linear\nL1.W[:, :] = [1, 2]\nL1.b[:] = [one]",
    )))
}

/// A second call on the aim part of a host whose budget is 1.
fn budget_spent() -> Result<Error, Error> {
    let (reference, mut host) = d5_host()?;
    let candidate = Candidate::from(&reference);
    let mut aim = host.aim();
    aim.evaluate(&candidate)?;
    Ok(refused(aim.evaluate(&candidate)))
}

/// A second reading of the report part.
fn report_read() -> Result<Error, Error> {
    let (reference, mut host) = d5_host()?;
    host.report(&reference)?;
    Ok(refused(host.report(&reference)))
}

/// `net::forward` through a tanh layer, in exact arithmetic.
fn inexact_refused() -> Result<Error, Error> {
    Ok(refused(forward(&parse("arch 1-1 tanh")?, &[Rational::ONE])))
}

/// The largest integer a rational holds, plus one.
fn overflow() -> Result<Error, Error> {
    Ok(refused(
        Rational::integer(i128::MAX).checked_add(&Rational::ONE),
    ))
}

/// A rational with a zero denominator.
fn outside_domain() -> Result<Error, Error> {
    Ok(refused(Rational::new(1, 0)))
}

#[test]
fn a_text_with_unreadable_lines_is_refused_with_each_of_them() -> Result<(), Error> {
    let errors = vec![
        (2, "2 values for 1 place".into()),
        (3, "not a number".into()),
    ];
    assert_eq!(grammar_error()?, Error::GrammarError { errors });
    Ok(())
}

#[test]
fn a_call_past_the_budget_is_refused() -> Result<(), Error> {
    assert_eq!(budget_spent()?, Error::BudgetSpent { budget: 1 });
    Ok(())
}

#[test]
fn the_report_part_is_refused_a_second_time() -> Result<(), Error> {
    assert_eq!(report_read()?, Error::ReportRead);
    Ok(())
}

#[test]
fn tanh_in_exact_arithmetic_is_refused_never_approximated() -> Result<(), Error> {
    let operation = "tanh";
    assert_eq!(inexact_refused()?, Error::InexactRefused { operation });
    Ok(())
}

#[test]
fn an_overflowing_sum_is_refused_never_wrapped() -> Result<(), Error> {
    let operation = "rational addition";
    assert_eq!(overflow()?, Error::Overflow { operation });
    Ok(())
}

#[test]
fn a_zero_denominator_is_refused() -> Result<(), Error> {
    let (operation, reason) = ("a rational", "the denominator is zero".into());
    assert_eq!(
        outside_domain()?,
        Error::OutsideDomain { operation, reason }
    );
    Ok(())
}

#[test]
fn every_variant_is_returned_by_a_public_function() -> Result<(), Error> {
    let refusals: [Refusal; 6] = [
        grammar_error,
        budget_spent,
        report_read,
        inexact_refused,
        overflow,
        outside_domain,
    ];
    let mut names = Vec::new();
    for refusal in refusals {
        names.push(refusal()?.name());
    }
    assert_eq!(names, Error::NAMES);
    Ok(())
}
