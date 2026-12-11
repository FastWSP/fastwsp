//! The notebook's checks of NB §5, the faults: one test for each, under the claim it ports.

use fastwsp::ground::net::{Mode, Network};
use fastwsp::ground::num::Rational;
use fastwsp::law::count::edit_size;
use fastwsp::law::table::{agreement, Point};
use fastwsp::make::data::{from_rule, Points};
use fastwsp::make::fault::{is_invisible, plant, Fault};
use fastwsp::Error;

/// D5's reference and its points.
fn d5() -> Result<(Network<Rational>, Vec<Point>), Error> {
    let table = from_rule("D5", None)?;
    let Points::Classes(points) = table.points else {
        unreachable!("D5 has classes")
    };
    Ok((table.reference, points))
}

/// The four faults of NB §5.1, planted in `net`: the hot unit, the output bias, the swapped
/// outputs and the mirrored inputs.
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

/// every planted fault lowers the accuracy below 100%: to 7/16, 11/32, 3/32 and 55/256 (43.8%,
/// 34.4%, 9.4% and 21.5%)
#[test]
fn every_planted_fault_lowers_the_accuracy() -> Result<(), Error> {
    let (net, points) = d5()?;
    let accuracies = the_four_faults(&net)?
        .iter()
        .map(|f| agreement(f, &points, Mode::Exact))
        .collect::<Result<Vec<_>, Error>>()?;
    assert_eq!(
        accuracies,
        [
            Rational::new(7, 16)?,
            Rational::new(11, 32)?,
            Rational::new(3, 32)?,
            Rational::new(55, 256)?
        ]
    );
    Ok(())
}

/// the two visible faults change the set of numbers in the network
#[test]
fn the_two_visible_faults_change_the_numbers() -> Result<(), Error> {
    let (net, _) = d5()?;
    assert!(!is_invisible(
        &plant(&net, Fault::HotUnit { unit: 3 })?,
        &net
    ));
    assert!(!is_invisible(
        &plant(&net, Fault::OutputBias { row: 0 })?,
        &net
    ));
    Ok(())
}

/// the two invisible faults leave exactly the same numbers, in other places
#[test]
fn the_two_invisible_faults_leave_exactly_the_same_numbers() -> Result<(), Error> {
    let (net, _) = d5()?;
    let swapped = plant(&net, Fault::SwappedOutputs { rows: (1, 2) })?;
    let mirrored = plant(&net, Fault::MirroredInputs { columns: (0, 2) })?;
    assert!(is_invisible(&swapped, &net));
    assert!(is_invisible(&mirrored, &net));
    Ok(())
}

/// the output-bias fault is repaired by an edit of one weight; the four faults differ from the
/// healthy network in 2, 1, 6 and 8 weights
#[test]
fn the_four_faults_differ_in_2_1_6_and_8_weights() -> Result<(), Error> {
    let (net, _) = d5()?;
    let sizes = the_four_faults(&net)?
        .iter()
        .map(|f| edit_size(f, &net))
        .collect::<Result<Vec<_>, Error>>()?;
    assert_eq!(sizes, [2, 1, 6, 8]);
    Ok(())
}

/// recovery is 1 when the edit restores the healthy network, 0 when it changes nothing
#[test]
fn recovery_is_1_for_a_restoring_edit_and_0_for_none() -> Result<(), Error> {
    let (net, points) = d5()?;
    let swapped = plant(&net, Fault::SwappedOutputs { rows: (1, 2) })?;
    let restored = plant(&swapped, Fault::SwappedOutputs { rows: (1, 2) })?;
    let score = |n: &Network<Rational>| agreement(n, &points, Mode::Exact);
    let lost = score(&net)?.checked_sub(&score(&swapped)?)?;
    let recovery = |n: &Network<Rational>| -> Result<Rational, Error> {
        score(n)?.checked_sub(&score(&swapped)?)?.checked_div(&lost)
    };
    assert_eq!(recovery(&restored)?, Rational::integer(1));
    assert_eq!(recovery(&swapped)?, Rational::integer(0));
    Ok(())
}
