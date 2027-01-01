//! The words of a choice: the one protocol by which a caller names, with a plain word, one of the
//! behaviours a method offers.
//!
//! A choice selects one of several behaviours of a method, each exact, the released one the default
//! where the type has one: a [`Rounding`](crate::ground::wide::Rounding), a
//! [`Method`](crate::ground::pick::Method) of apportionment, a [`Unit`](crate::ground::span::Unit)
//! of offsets. Every such type whose values are plain words, with no number or other value inside
//! them, keeps [`Choice`]: it lists its values, the word of each in the same order, and the
//! operation a refused word names. The Python and JavaScript bindings read every such word through
//! [`Choice::read`] and nothing else, so that a word means one value on every surface and a wrong
//! word is refused in one way.
//!
//! ```
//! use fastwsp::ground::wide::Rounding;
//! use fastwsp::{Choice, Error};
//!
//! assert_eq!(Rounding::read("floor")?, Rounding::Floor);
//! assert_eq!(Rounding::Ceiling.word(), "ceiling");
//! assert_eq!(Rounding::ALL.len(), Rounding::WORDS.len());
//! assert!(matches!(
//!     Rounding::read("Floor"),
//!     Err(Error::OutsideDomain { operation: "a rounding", .. })
//! ));
//! # Ok::<(), fastwsp::Error>(())
//! ```

use crate::Error;

/// A choice a caller makes by a word: every value of the type, its words in the same order, and
/// what a refusal of a word names.
pub trait Choice: Copy + Eq + Sized + 'static {
    /// What a refused word is refused as, the `operation` of `OutsideDomain`: `"a rounding"`.
    const OPERATION: &'static str;
    /// Every value, in declaration order.
    const ALL: &'static [Self];
    /// The word of each, in the order of `ALL`.
    const WORDS: &'static [&'static str];

    /// Its word.
    fn word(self) -> &'static str {
        // ALL and WORDS have one length and ALL holds every value, as the protocol's test holds:
        // the empty word is never given.
        let at = Self::ALL.iter().position(|&c| c == self).unwrap_or(0);
        Self::WORDS.get(at).copied().unwrap_or_default()
    }

    /// The value a word names, the word matched exactly. Any other word is `OutsideDomain` with
    /// `OPERATION` and the reason `{word:?} is not "a", "b" or "c"`, every word in the order of
    /// `WORDS`. A type whose released reader refuses in other words reads through that reader.
    fn read(word: &str) -> Result<Self, Error> {
        Self::WORDS
            .iter()
            .position(|&w| w == word)
            .and_then(|at| Self::ALL.get(at).copied())
            .ok_or_else(|| Error::OutsideDomain {
                operation: Self::OPERATION,
                reason: format!("{word:?} is not {}", listed(Self::WORDS)),
            })
    }
}

/// The words quoted, joined by `, ` and with ` or ` before the last.
fn listed(words: &[&str]) -> String {
    let quoted: Vec<String> = words.iter().map(|w| format!("{w:?}")).collect();
    match quoted.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} or {last}", rest.join(", ")),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::Choice;
    use crate::ground::{num, pick, seed, span, text, vec, wide};
    use crate::law::count;
    use crate::measure::stat;
    use crate::search::repair;
    use crate::Error;

    /// The protocol's laws on one type: one word for each value, in the order of `ALL`, distinct,
    /// read back to the value; every other word refused as `OPERATION`. The number of values.
    fn holds<T: Choice + std::fmt::Debug>() -> usize {
        assert_eq!(T::ALL.len(), T::WORDS.len(), "{}", T::OPERATION);
        assert!(T::ALL.len() >= 2, "{}", T::OPERATION);
        let mut wrong = vec![String::new(), "none of them".to_string()];
        for (i, &c) in T::ALL.iter().enumerate() {
            assert_eq!(c.word(), T::WORDS[i]);
            assert_eq!(T::read(c.word()), Ok(c));
            assert!(
                T::WORDS[..i].iter().all(|&w| w != T::WORDS[i]),
                "{}",
                T::WORDS[i]
            );
            assert!(T::ALL[..i].iter().all(|&d| d != c), "{c:?}");
            wrong.push(c.word().to_uppercase());
            wrong.push(format!("{} ", c.word()));
        }
        for w in &wrong {
            match T::read(w) {
                Err(Error::OutsideDomain { operation, .. }) => {
                    assert_eq!(operation, T::OPERATION, "{w:?}")
                }
                other => panic!("{w:?} gave {other:?}"),
            }
        }
        T::ALL.len()
    }

    /// The default of a type that has one is among its values.
    fn defaults<T: Choice + Default>() -> bool {
        T::ALL.contains(&T::default())
    }

    /// Every type that keeps the protocol, as its file and its name.
    const KEPT: [(&str, &str); 16] = [
        ("wide", "Rounding"),
        ("wide", "Edge"),
        ("wide", "Pivot"),
        ("wide", "Zeros"),
        ("wide", "ErrorUnit"),
        ("num", "BudgetEnd"),
        ("pick", "Method"),
        ("seed", "Scale"),
        ("vec", "Family"),
        ("vec", "Coding"),
        ("span", "Unit"),
        ("stat", "Tail"),
        ("stat", "PairOrder"),
        ("text", "Layout"),
        ("count", "Layout"),
        ("repair", "Winnow"),
    ];

    #[test]
    fn every_choice_reads_its_words_and_refuses_every_other() {
        let sizes = [
            holds::<wide::Rounding>(),
            holds::<wide::Edge>(),
            holds::<wide::Pivot>(),
            holds::<wide::Zeros>(),
            holds::<wide::ErrorUnit>(),
            holds::<num::BudgetEnd>(),
            holds::<pick::Method>(),
            holds::<seed::Scale>(),
            holds::<vec::Family>(),
            holds::<vec::Coding>(),
            holds::<span::Unit>(),
            holds::<stat::Tail>(),
            holds::<stat::PairOrder>(),
            holds::<text::Layout>(),
            holds::<count::Layout>(),
            holds::<repair::Winnow>(),
        ];
        assert_eq!(sizes, [6, 3, 2, 2, 3, 2, 3, 2, 3, 3, 3, 3, 2, 2, 2, 2]);
        assert!(defaults::<wide::Rounding>() && defaults::<wide::Edge>());
        assert!(defaults::<wide::Pivot>() && defaults::<num::BudgetEnd>());
        assert!(defaults::<wide::Zeros>() && defaults::<wide::ErrorUnit>());
        assert!(defaults::<text::Layout>() && defaults::<count::Layout>());
        // The words the released readers refuse with are kept, byte for byte.
        let reason = |e: Result<wide::Rounding, Error>| match e {
            Err(Error::OutsideDomain { reason, .. }) => reason,
            other => panic!("{other:?}"),
        };
        assert_eq!(
            reason(wide::Rounding::read("up")),
            r#""up" is not "nearest_even", "floor", "ceiling", "towards_zero", "away_from_zero" or "nearest_away""#
        );
        assert_eq!(
            format!("{:?}", wide::Pivot::read("last")),
            format!(
                "{:?}",
                Err::<wide::Pivot, _>(Error::OutsideDomain {
                    operation: "a pivot rule",
                    reason: r#""last" is not "first" or "fewest_bits""#.into(),
                })
            )
        );
        assert_eq!(
            repair::Winnow::read("grow"),
            Err(Error::OutsideDomain {
                operation: "Winnow",
                reason: r#""grow" is not a variant: eliminate or demote"#.into(),
            })
        );
    }

    /// Every `impl Choice for` in the crate's source is one of `KEPT`, and each of `KEPT` is there:
    /// a new choice cannot go untested.
    #[test]
    fn every_choice_of_the_source_is_tested() {
        fn walk(dir: &std::path::Path, found: &mut Vec<(String, String)>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    walk(&path, found);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    let stem = path.file_stem().unwrap().to_string_lossy().into_owned();
                    let source = std::fs::read_to_string(&path).unwrap();
                    for line in source.lines() {
                        if let Some(rest) = line.trim().strip_prefix("impl crate::Choice for ") {
                            let name = rest.trim_end_matches(['{', ' ', '\r']).to_string();
                            found.push((stem.clone(), name));
                        }
                    }
                }
            }
        }
        let mut found = Vec::new();
        walk(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut found,
        );
        found.sort();
        let mut kept: Vec<(String, String)> =
            KEPT.iter().map(|&(f, t)| (f.into(), t.into())).collect();
        kept.sort();
        assert_eq!(found, kept);
    }
}
