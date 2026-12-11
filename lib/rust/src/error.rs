//! One error type for every refusal.
//!
//! No public function of fastwsp panics. Anything it refuses comes back as an [`Error`] that
//! names what was refused and why. In Python each variant is an exception of the same name,
//! a subclass of `fastwsp.Refused`.
//!
//! The variants are the refusals the design names. Their fields are provisional until the
//! functions that return them exist.

use std::fmt;

/// What fastwsp refused, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// A text did not read under the one grammar. One unreadable line refuses the whole text, and
    /// every unreadable line is reported.
    GrammarError {
        /// Each line that did not read, counted from 1, with what was wrong with it.
        errors: Vec<(usize, String)>,
    },
    /// A candidate failed one of the validity gates.
    GateFailed {
        /// The gate that refused it.
        gate: &'static str,
        /// Why.
        reason: String,
    },
    /// The oracle's budget is spent.
    BudgetSpent {
        /// The budget, in evaluations.
        budget: u32,
    },
    /// The report part was asked for a second time. It can be read once.
    ReportRead,
    /// Something was asked for that has no exact value, such as tanh of a rational or, in Python
    /// or JavaScript, a float where an exact number is expected. It is refused, never approximated.
    InexactRefused {
        /// The operation that has no exact result.
        operation: &'static str,
    },
    /// An exact integer operation would overflow. Overflow is refused, never wrapped.
    Overflow {
        /// The operation that would overflow.
        operation: &'static str,
    },
    /// An input lies outside the domain of the operation: a zero denominator, a non-positive
    /// scale, a network with no layers.
    OutsideDomain {
        /// The operation that refused it.
        operation: &'static str,
        /// What lies outside the domain.
        reason: String,
    },
}

impl Error {
    /// The name of every variant, in declaration order. Python has one exception per name.
    pub const NAMES: [&'static str; 7] = [
        "GrammarError",
        "GateFailed",
        "BudgetSpent",
        "ReportRead",
        "InexactRefused",
        "Overflow",
        "OutsideDomain",
    ];

    /// The name of this error's variant.
    pub const fn name(&self) -> &'static str {
        match self {
            Self::GrammarError { .. } => "GrammarError",
            Self::GateFailed { .. } => "GateFailed",
            Self::BudgetSpent { .. } => "BudgetSpent",
            Self::ReportRead => "ReportRead",
            Self::InexactRefused { .. } => "InexactRefused",
            Self::Overflow { .. } => "Overflow",
            Self::OutsideDomain { .. } => "OutsideDomain",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::GrammarError { errors } => match errors.as_slice() {
                [] => write!(f, "the text does not read"),
                [(line, reason)] => write!(f, "line {line} does not read: {reason}"),
                [(line, reason), rest @ ..] => write!(
                    f,
                    "line {line} does not read: {reason}; and {} more lines",
                    rest.len()
                ),
            },
            Self::GateFailed { gate, reason } => write!(f, "the {gate} gate refused it: {reason}"),
            Self::BudgetSpent { budget } => {
                write!(f, "the budget of {budget} evaluations is spent")
            }
            Self::ReportRead => write!(f, "the report part has already been read"),
            Self::InexactRefused { operation } => {
                write!(
                    f,
                    "{operation} has no exact result; it is refused, never approximated"
                )
            }
            Self::Overflow { operation } => write!(f, "{operation} would overflow"),
            Self::OutsideDomain { operation, reason } => {
                write!(f, "{operation} is not defined here: {reason}")
            }
        }
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::Error;

    fn one_of_each() -> Vec<Error> {
        vec![
            Error::GrammarError {
                errors: vec![(1, "nan is not a number".into())],
            },
            Error::GateFailed {
                gate: "shape",
                reason: "a wrong count".into(),
            },
            Error::BudgetSpent { budget: 10 },
            Error::ReportRead,
            Error::InexactRefused { operation: "tanh" },
            Error::Overflow {
                operation: "multiplication",
            },
            Error::OutsideDomain {
                operation: "rational division",
                reason: "division by zero".into(),
            },
        ]
    }

    #[test]
    fn names_list_every_variant_once_in_order() {
        let names: Vec<&str> = one_of_each().iter().map(Error::name).collect();
        assert_eq!(names, Error::NAMES);
    }

    #[test]
    fn every_error_says_what_was_refused() {
        for e in one_of_each() {
            assert!(!e.to_string().is_empty(), "{} has no message", e.name());
        }
    }
}
