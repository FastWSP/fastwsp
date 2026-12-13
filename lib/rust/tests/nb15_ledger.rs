//! The notebook's checks of NB §15, the ledger: one test for each, under the claim it ports.
//!
//! A check that draws from a seed is a public function of the seed, `…_under`: its test runs it
//! under the notebook's seed, and `seeds.rs` under seeds 0 … 99.

use fastwsp::ground::net::Mode;
use fastwsp::ground::num::Rational;
use fastwsp::ground::seed::Seed;
use fastwsp::ground::text::{render, Digits, Layout};
use fastwsp::make::data::from_rule;
use fastwsp::measure::ledger::{
    first_break, hex, replay, sha256, Chain, Divergence, Ledger, Record, Session, ZERO,
};
use fastwsp::measure::oracle::{Batch, Budget};
use fastwsp::Error;

/// The seed the notebook's checks use.
const NOTEBOOK: Seed = Seed(20_261_204);

/// Whether `bytes` holds `part`.
fn holds(bytes: &[u8], part: &[u8]) -> bool {
    bytes.windows(part.len()).any(|w| w == part)
}

/// `bytes` with the one `from` in it changed to `to`.
fn replace_once(bytes: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    let at = bytes
        .windows(from.len())
        .position(|w| w == from)
        .expect("the part to change");
    [&bytes[..at], to, &bytes[at + from.len()..]].concat()
}

/// each record carries the hash of the one before: a ledger of three records and its end chain from
/// 64 zeros, a chain passing through gives the same bytes keeping only its head, and a record
/// changed breaks the chain at the record after it
#[test]
fn each_record_carries_the_hash_of_the_one_before() -> Result<(), Error> {
    let records = [
        Record::new(
            "evaluate",
            "-",
            &[("in.candidate", "x".into()), ("out.score", "5/8".into())],
        ),
        Record::new("evaluate", "-", &[("out.score", "3/4".into())]),
        Record::new("report", "-", &[("out.score", "1".into())]),
    ];
    let (mut ledger, mut chain) = (Ledger::new(), Chain::new());
    let mut given = Vec::new();
    for record in &records {
        given.push(chain.append(record)?);
        ledger.append(record)?;
    }
    ledger.end()?;
    given.push(chain.end()?);
    let kept = ledger.records();
    let prev = |digest: &str| [b"\nprev 64\n".as_slice(), digest.as_bytes(), b"\n"].concat();
    assert!(holds(&kept[0], &prev(ZERO)));
    assert!(kept
        .windows(2)
        .all(|p| holds(&p[1], &prev(&hex(&sha256(&p[0]))))));
    assert_eq!(given.concat(), ledger.bytes());
    let last = hex(&sha256(kept.last().expect("an end")));
    assert_eq!((chain.head(), ledger.head()), (last.as_str(), last.clone()));
    let mut changed = kept.to_vec();
    changed[1] = replace_once(&changed[1], b"3/4", b"7/8");
    assert_eq!((first_break(kept), first_break(&changed)), (None, Some(2)));
    Ok(())
}

/// a session's ledger replays to identical bytes: three calls on D5, a fourth refused and the
/// report read once make 8 records that replay whole; a record cut off is found as no end, and a
/// score changed is named by its record and field
#[test]
fn a_sessions_ledger_replays_to_identical_bytes() -> Result<(), Error> {
    a_sessions_ledger_replays_to_identical_bytes_under(NOTEBOOK)
}

pub fn a_sessions_ledger_replays_to_identical_bytes_under(seed: Seed) -> Result<(), Error> {
    let d5 = render(
        &from_rule("D5", None)?.reference,
        Layout::Dense,
        Digits::Exact,
    );
    let mut session = Session::new("D5", seed, Budget(3), Some(Batch::new(8)?), Mode::Exact)?;
    let scores = [d5.as_str(), "not a network", d5.as_str()]
        .map(|a| session.evaluate(a).map(|(score, _)| score));
    let [a, b, c] = scores;
    assert_eq!(
        [a?, b?, c?],
        [Some(Rational::ONE), None, Some(Rational::ONE)]
    );
    session.evaluate(&d5)?;
    assert_eq!(session.evaluate(&d5).unwrap_err().name(), "BudgetSpent");
    assert_eq!(session.report(&d5)?, Rational::ONE);
    let records = session.finish().records().to_vec();
    assert_eq!(
        (records.len(), first_break(&records), replay(&records)),
        (8, None, None)
    );
    assert_eq!(replay(&records[..7]), Some(Divergence::NoEnd));
    let mut changed = records.clone();
    changed[1] = replace_once(&changed[1], b"out.score 1\n1\n", b"out.score 1\n0\n");
    let named = Divergence::At {
        record: 1,
        field: "out.score".into(),
    };
    assert_eq!(replay(&changed), Some(named));
    Ok(())
}
