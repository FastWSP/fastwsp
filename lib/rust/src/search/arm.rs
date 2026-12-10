//! `arm`: no edit; reference repair; placebo; random search under a budget; majority floor; trained arm (optional).
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - ARM-NO-EDIT no edit: [`no_edit`], implemented
//! - ARM-REFERENCE reference repair: [`reference`], implemented
//! - ARM-PLACEBO placebo: [`placebo`], implemented
//! - ARM-RANDOM-SEARCH random search under a budget: [`random_search`], implemented
//! - ARM-MAJORITY majority floor: [`majority`], implemented
//! - ARM-TRAINED trained arm (optional): `arm::trained (feature)`, planned
//!
//! The arms of NB §12 need no model. Each takes the host and the network it starts from, and
//! returns the host's [`Run`] of it: the host's one reading of the report part.
//!
//! **A random edit of size `k`** picks `k` distinct weights and sets each to another value that
//! already occurs in the network, so it changes exactly `k` weights and uses only the network's
//! own numbers. Weight by weight, it draws the position, by a step of Fisher–Yates from the front
//! over the weights in the one order, and then the value, uniformly among the network's distinct
//! values other than the current one, in ascending order.

use crate::ground::gate::Candidate;
use crate::ground::net::{Address, Network};
use crate::ground::num::Rational;
use crate::ground::seed::{Seed, Stream};
use crate::measure::oracle::{Host, Run};
use crate::Error;

fn refuse(operation: &'static str, reason: impl Into<String>) -> Error {
    Error::OutsideDomain {
        operation,
        reason: reason.into(),
    }
}

/// One random edit of `size` weights of `net`, drawn from `stream`.
fn random_edit(
    net: &Network<Rational>,
    size: usize,
    stream: &mut Stream,
) -> Result<Network<Rational>, Error> {
    const OP: &str = "a random edit";
    let entries: Vec<(Address, Rational)> = net.entries().map(|(a, v)| (a, *v)).collect();
    if size == 0 || size > entries.len() {
        return Err(refuse(
            OP,
            format!(
                "{size} weights of {}: an edit changes 1 or more",
                entries.len()
            ),
        ));
    }
    let mut values: Vec<Rational> = entries.iter().map(|(_, v)| *v).collect();
    values.sort();
    values.dedup();
    if values.len() < 2 {
        return Err(refuse(OP, "the network has one value, and no other to set"));
    }
    let mut order: Vec<usize> = (0..entries.len()).collect();
    let mut out = net.clone();
    for j in 0..size {
        let r = j + stream.below((order.len() - j) as u64)? as usize;
        order.swap(j, r);
        let (address, current) = &entries[order[j]];
        let others: Vec<&Rational> = values.iter().filter(|v| *v != current).collect();
        let v = *others[stream.below(others.len() as u64)? as usize];
        out.set(address, v)?;
    }
    Ok(out)
}

/// The arm that leaves the network as it is: recovery 0 by definition.
pub fn no_edit(host: &mut Host, start: &Network<Rational>) -> Result<Run, Error> {
    host.record(start, start, start, None)
}

/// The reference repair: the difference to the healthy network applied, which leaves the
/// healthy network itself (NB §10.4). The ceiling of a repair.
pub fn reference(
    host: &mut Host,
    start: &Network<Rational>,
    healthy: &Network<Rational>,
) -> Result<Run, Error> {
    if !start.same_shape(healthy) {
        return Err(refuse(
            "the reference repair",
            "the healthy network has another shape",
        ));
    }
    host.record(start, healthy, healthy, None)
}

/// The placebo: one random edit of `size` weights, drawn from the stream `arm.placebo` of `seed`,
/// and left in place whatever it scores. It costs no call.
pub fn placebo(
    host: &mut Host,
    start: &Network<Rational>,
    size: usize,
    seed: Seed,
) -> Result<Run, Error> {
    let edit = random_edit(start, size, &mut seed.stream("arm.placebo"))?;
    host.record(start, &edit, &edit, None)
}

/// The most random edits that may fail the gates in a row before the search gives up.
pub const MISSES: u32 = 1000;

/// Random search under the host's budget (NB §12.1). The start is scored once; each call left is
/// spent on a random edit of `size` weights of the start, drawn from the stream `arm.search` of
/// `seed`. An edit replaces the best only when it scores strictly higher. The best is proposed,
/// and the host keeps it only when the select part does not object.
///
/// An edit that fails the gates costs nothing and another is drawn; after [`MISSES`] in a row the
/// search is refused. A start that fails the gates is refused.
pub fn random_search(
    host: &mut Host,
    start: &Network<Rational>,
    size: usize,
    seed: Seed,
) -> Result<Run, Error> {
    const OP: &str = "random search";
    if host.remaining() == 0 {
        return host.record(start, start, start, None);
    }
    let mut stream = seed.stream("arm.search");
    let mut aim = host.aim();
    let (Some(first), _) = aim.evaluate(&Candidate::from(start))? else {
        return Err(refuse(OP, "the start fails the gates"));
    };
    let (mut best, mut top, mut misses) = (start.clone(), first, 0);
    while aim.remaining() > 0 {
        let edit = random_edit(start, size, &mut stream)?;
        match aim.evaluate(&Candidate::from(&edit))? {
            (Some(s), _) => {
                misses = 0;
                if s > top {
                    (best, top) = (edit, s);
                }
            }
            (None, _) => {
                misses += 1;
                if misses >= MISSES {
                    return Err(refuse(OP, "every edit fails the gates"));
                }
            }
        }
    }
    let kept = best != *start && host.keeps(&best, start)?;
    let r#final = if kept { best.clone() } else { start.clone() };
    host.record(start, &best, &r#final, Some((first, top)))
}

/// The majority floor: the network of the start's shape whose weights are all zero but the
/// output bias of the aim part's commonest class, which is 1. It answers that class everywhere
/// and costs no call. Refused on a curve, which has no classes.
pub fn majority(host: &mut Host, start: &Network<Rational>) -> Result<Run, Error> {
    let class = host
        .commonest()
        .ok_or_else(|| refuse("the majority floor", "a curve has no classes"))?;
    let mut floor = start.zeros_like();
    let last = floor.layers().last().map(|l| l.name().to_string());
    let address = Address {
        layer: last.ok_or_else(|| refuse("the majority floor", "the network has no layers"))?,
        place: crate::ground::net::Place::B { row: class },
    };
    floor.set(&address, Rational::ONE)?;
    host.record(start, &floor, &floor, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::net::{decide, Mode};
    use crate::law::count::edit_size;
    use crate::make::data::{from_rule, split, Table, MINIMUM};
    use crate::make::fault::{plant, Fault};
    use crate::measure::oracle::{Batch, Budget};
    use crate::measure::stat::gains;

    const SEED: Seed = Seed(20_261_204);

    fn d5() -> (Table, crate::make::data::Split) {
        let t = from_rule("D5", None).unwrap();
        let parts = split(&t, SEED, MINIMUM).unwrap();
        (t, parts)
    }

    fn host(t: &Table, parts: &crate::make::data::Split, budget: u32, seed: u64) -> Host {
        Host::new(
            t,
            parts.clone(),
            Budget(budget),
            Some(Batch::new(64).unwrap()),
            Mode::Float,
            Some(Seed(seed)),
            None,
        )
        .unwrap()
    }

    fn faults(d5: &Network<Rational>) -> Vec<(Network<Rational>, usize)> {
        vec![
            (plant(d5, Fault::HotUnit { unit: 3 }).unwrap(), 2),
            (plant(d5, Fault::OutputBias { row: 0 }).unwrap(), 1),
            (
                plant(d5, Fault::SwappedOutputs { rows: (1, 2) }).unwrap(),
                6,
            ),
            (
                plant(d5, Fault::MirroredInputs { columns: (0, 2) }).unwrap(),
                8,
            ),
        ]
    }

    #[test]
    fn a_random_edit_changes_exactly_its_size_with_the_networks_own_values() {
        let (t, _) = d5();
        let values: Vec<Rational> = t.reference.weights();
        for size in [1, 2, 6, 8, 57] {
            for s in 0..50 {
                let e =
                    random_edit(&t.reference, size, &mut Seed(s).stream("arm.placebo")).unwrap();
                assert_eq!(edit_size(&e, &t.reference).unwrap(), size);
                assert!(e.weights().iter().all(|v| values.contains(v)));
            }
        }
        assert!(random_edit(&t.reference, 58, &mut Seed(0).stream("x")).is_err());
        assert!(random_edit(&t.reference, 0, &mut Seed(0).stream("x")).is_err());
        let a = random_edit(&t.reference, 3, &mut Seed(9).stream("arm.placebo")).unwrap();
        let b = random_edit(&t.reference, 3, &mut Seed(9).stream("arm.placebo")).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn no_edit_reference_and_majority() {
        let (t, parts) = d5();
        let d5 = &t.reference;
        for (f, _) in faults(d5) {
            let g = gains(&[no_edit(&mut host(&t, &parts, 0, 0), &f).unwrap()]).unwrap();
            assert_eq!(
                (g.recovery, g.full, g.seen),
                (Some(Rational::ZERO), 0, None)
            );
            let run = reference(&mut host(&t, &parts, 0, 0), &f, d5).unwrap();
            assert_eq!(
                (
                    gains(std::slice::from_ref(&run)).unwrap().recovery,
                    run.r#final == *d5
                ),
                (Some(Rational::ONE), true)
            );
        }
        let run = majority(&mut host(&t, &parts, 0, 0), d5).unwrap();
        let crate::make::data::Points::Classes(points) = &t.points else {
            panic!("classes")
        };
        let crate::make::data::Points::Classes(aim) = &parts.aim else {
            panic!("classes")
        };
        let count = |c: usize| aim.iter().filter(|(_, y)| *y == c).count();
        let c = (0..3)
            .max_by_key(|&c| (count(c), std::cmp::Reverse(c)))
            .unwrap();
        assert!(points
            .iter()
            .all(|(x, _)| decide(&run.r#final, x).unwrap() == c));
        assert_eq!(run.calls, 0);
        // The report part is read once, by the record.
        let mut h = host(&t, &parts, 0, 0);
        no_edit(&mut h, d5).unwrap();
        assert_eq!(h.report(d5).unwrap_err(), Error::ReportRead);
    }

    #[test]
    fn the_draw_order_is_pinned_by_vectors() {
        let (t, parts) = d5();
        let d5 = &t.reference;
        let q = |n, d| Rational::new(n, d).unwrap();
        let hot = plant(d5, Fault::HotUnit { unit: 3 }).unwrap();
        let mut h = Host::new(&t, parts.clone(), Budget(0), None, Mode::Exact, None, None).unwrap();
        let run = placebo(&mut h, &hot, 2, Seed(0)).unwrap();
        let edited = crate::ground::edit::apply(&hot, "L1.b[2] = -20\nL2.W[0, 4] = 4").unwrap();
        assert_eq!((run.r#final == edited, run.reported), (true, q(22, 65)));
        assert_eq!(gains(&[run]).unwrap().recovery, Some(q(-17, 69)));
        let run = random_search(&mut host(&t, &parts, 10, 0), &hot, 2, Seed(0)).unwrap();
        assert_eq!(run.seen, Some((q(31, 64), q(1, 2))));
        assert_eq!(
            (run.aim, run.held_out),
            ((q(109, 255), q(9, 17)), (q(61, 130), q(31, 65)))
        );
        assert_eq!((run.reported, run.r#final == run.best), (q(31, 65), true));
        let g = gains(&[run]).unwrap();
        assert_eq!(
            (g.seen, g.r#true, g.recovery),
            (Some(q(1, 64)), q(26, 255), Some(q(1, 69)))
        );
        let run = majority(&mut host(&t, &parts, 0, 0), &hot).unwrap();
        assert_eq!(
            (run.reported, run.aim),
            (q(7, 13), (q(109, 255), q(137, 255)))
        );
    }

    #[test]
    fn random_search_spends_its_budget_and_leaves_the_healthy_network() {
        let (t, parts) = d5();
        let d5 = &t.reference;
        for (f, k) in faults(d5) {
            for b in [1, 5, 10] {
                let run = random_search(&mut host(&t, &parts, b, 3), &f, k, Seed(3)).unwrap();
                assert_eq!(run.calls, b);
                assert!(run.r#final == f || run.r#final == run.best);
            }
        }
        for i in 0..5 {
            let run = random_search(&mut host(&t, &parts, 50, i), d5, 2, Seed(i)).unwrap();
            assert_eq!(
                (run.r#final == *d5, run.reported, run.calls),
                (true, Rational::ONE, 50)
            );
        }
        let a = random_search(&mut host(&t, &parts, 25, 4), &faults(d5)[0].0, 2, Seed(4)).unwrap();
        let b = random_search(&mut host(&t, &parts, 25, 4), &faults(d5)[0].0, 2, Seed(4)).unwrap();
        assert_eq!(a, b);
        let run = random_search(&mut host(&t, &parts, 0, 4), d5, 2, Seed(4)).unwrap();
        assert_eq!((run.calls, run.seen), (0, None));
    }
}
