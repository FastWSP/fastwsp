//! `choose`: choose among k candidates.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - CHOOSE-BEST-OF-K choose among k candidates: [`pick`], implemented
//!
//! NB P6 and §8.3: success with several candidates is an offer times a choice. More candidates
//! raise the offer and do nothing for a pick at random, so a rule for choosing is worth what it
//! adds over the random pick, and that is known only statistically. This rule is the host's
//! non-regression check (NB §11.2) applied to k candidates at once: it ranks them on the select
//! part, which costs no call and whose scores never reach the programmer, and keeps the report
//! part unread.

use crate::ground::gate::Candidate;
use crate::ground::num::Rational;
use crate::measure::oracle::Host;
use crate::Error;

/// The candidate to keep: the one scoring highest on the host's select part, a tie going to the
/// lowest index. A candidate that does not read, or fails a free gate, is never kept; `None` when
/// every candidate does. It costs no call, and no score leaves the host. Refused with no
/// candidates, since a choice among none is not a choice.
///
/// # Example
///
/// ```
/// use fastwsp::ground::gate::Candidate;
/// use fastwsp::ground::net::Mode;
/// use fastwsp::ground::seed::Seed;
/// use fastwsp::make::data::{from_rule, split};
/// use fastwsp::make::fault::{plant, Fault};
/// use fastwsp::measure::oracle::{Budget, Host};
/// use fastwsp::search::choose::pick;
///
/// let d7 = from_rule("D7", None)?;
/// let host = Host::new(&d7, split(&d7, Seed(1), 5)?, Budget(0), None, Mode::Exact, None, None)?;
/// let faulty = plant(&d7.reference, Fault::HotUnit { unit: 1 })?;
/// let candidates = [Candidate::from(&faulty), Candidate::read("not a network"), Candidate::from(&d7.reference)];
/// // Chosen on the select part, which the programmer never sees; no call is spent.
/// assert_eq!(pick(&host, &candidates)?, Some(2));
/// assert!(pick(&host, &[]).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn pick(host: &Host, candidates: &[Candidate]) -> Result<Option<usize>, Error> {
    if candidates.is_empty() {
        return Err(Error::OutsideDomain {
            operation: "a choice",
            reason: "there are no candidates".into(),
        });
    }
    let mut best: Option<(usize, Rational)> = None;
    for (i, c) in candidates.iter().enumerate() {
        if !host.gates(c).is_empty() {
            continue;
        }
        let Ok(net) = c.network() else { continue };
        let s = host.select(&net)?;
        if best.as_ref().is_none_or(|(_, b)| s > *b) {
            best = Some((i, s));
        }
    }
    Ok(best.map(|(i, _)| i))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::net::Mode;
    use crate::ground::net::Network;
    use crate::ground::seed::Seed;
    use crate::ground::text::{render, Digits, Layout};
    use crate::make::data::{from_rule, split, MINIMUM};
    use crate::make::fault::{plant, Fault};
    use crate::measure::oracle::Budget;

    #[test]
    fn the_best_on_select_is_kept_and_nothing_is_spent() {
        let t = from_rule("D5", None).unwrap();
        let parts = split(&t, Seed(20_261_204), MINIMUM).unwrap();
        let host = Host::new(&t, parts, Budget(0), None, Mode::Exact, None, None).unwrap();
        let text = |n: &Network<Rational>| render(n, Layout::Dense, Digits::Exact);
        let d5 = text(&t.reference);
        let hot = text(&plant(&t.reference, Fault::HotUnit { unit: 3 }).unwrap());
        let bias = text(&plant(&t.reference, Fault::OutputBias { row: 0 }).unwrap());
        let read = |texts: &[&str]| texts.iter().map(|s| Candidate::read(s)).collect::<Vec<_>>();
        assert_eq!(pick(&host, &read(&[&hot, &d5, &bias])).unwrap(), Some(1));
        assert_eq!(pick(&host, &read(&[&d5, &d5])).unwrap(), Some(0));
        assert_eq!(
            pick(&host, &read(&["not a network", &hot])).unwrap(),
            Some(1)
        );
        assert_eq!(
            pick(&host, &read(&["not a network", "arch 3-2 linear"])).unwrap(),
            None
        );
        assert_eq!(host.calls(), 0);
        assert!(pick(&host, &[]).is_err());
    }
}
