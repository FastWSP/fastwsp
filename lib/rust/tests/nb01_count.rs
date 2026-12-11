//! The notebook's checks of NB §1, counting: one test for each, under the claim it ports.
//!
//! Each figure is one the cited source states; the test confirms that the law reproduces it.

use fastwsp::ground::edit::{apply, project_out};
use fastwsp::ground::num::Rational;
use fastwsp::ground::text::parse;
use fastwsp::law::count::{edit_share, edit_size, params};
use fastwsp::Error;

/// `changed` of `total` as a percentage, rounded to `digits` places as Python's `round` does.
fn percent(changed: u128, total: u128, digits: i32) -> Result<Rational, Error> {
    edit_share(changed, total)?
        .checked_mul(&Rational::integer(100))?
        .round(digits)
}

/// Takehi et al., game policy, 500-32-32-5: the law gives 17,253; the source states 17,253
#[test]
fn the_game_policy_has_17_253_weights() -> Result<(), Error> {
    assert_eq!(params(&[500, 32, 32, 5])?, 17_253);
    Ok(())
}

/// Takehi et al., diffusion MLP, 160-64-64-144: the law gives 23,824; the source states 23,824
#[test]
fn the_diffusion_mlp_has_23_824_weights() -> Result<(), Error> {
    assert_eq!(params(&[160, 64, 64, 144])?, 23_824);
    Ok(())
}

/// Takehi et al., car actor, 679-128-(5 x 128)-16: the law gives 171,664; the source states
/// 171,664
#[test]
fn the_car_actor_has_171_664_weights() -> Result<(), Error> {
    assert_eq!(params(&[679, 128, 128, 128, 128, 128, 128, 16])?, 171_664);
    Ok(())
}

/// Takehi et al., Go network, 243-(6 x 512)-82: the law gives 1,480,274; the source states
/// 1,480,274
#[test]
fn the_go_network_has_1_480_274_weights() -> Result<(), Error> {
    assert_eq!(params(&[243, 512, 512, 512, 512, 512, 512, 82])?, 1_480_274);
    Ok(())
}

/// Reini, per-layer counts of the car actor: 87,040 / 82,560 / 2,064
#[test]
fn the_car_actors_layers_have_87_040_82_560_and_2_064_weights() -> Result<(), Error> {
    assert_eq!(
        (
            params(&[679, 128])?,
            params(&[128; 6])?,
            params(&[128, 16])?
        ),
        (87_040, 82_560, 2_064)
    );
    Ok(())
}

/// Lindholz et al., K(9C+1) + n(49K+1) with K=10, C=1 gives 591 for 1 output and 6,974 for 14
#[test]
fn the_lindholz_count_gives_591_for_one_output_and_6_974_for_14() -> Result<(), Error> {
    assert_eq!(params(&[9, 10])? + params(&[490, 1])?, 591);
    assert_eq!(params(&[9, 10])? + params(&[490, 14])?, 6_974);
    Ok(())
}

/// Takehi et al.: 131,072 of 0.8 billion weights is 0.016%
#[test]
fn an_edit_of_131_072_of_0_8_billion_weights_is_0_016_percent() -> Result<(), Error> {
    assert_eq!(percent(131_072, 800_000_000, 3)?, Rational::new(16, 1000)?);
    Ok(())
}

/// Takehi et al.: 131,072 = 2 layers x 64 columns x 1,024 rows
#[test]
fn two_layers_of_64_columns_by_1_024_rows_are_131_072_weights() -> Result<(), Error> {
    let net = parse("arch 64-1024-1024 relu linear\nL1.W[:, :] = 1\nL2.W[:, :] = 1")?;
    let d = vec![Rational::integer(1); 1024];
    let columns: Vec<usize> = (0..64).collect();
    let one = apply(&net, &project_out(&net, "L1", &d, &columns)?)?;
    let two = apply(&one, &project_out(&one, "L2", &d, &columns)?)?;
    assert_eq!(edit_size(&net, &two)?, 131_072);
    Ok(())
}

/// Reini: 6,073 of 171,664 is 3.5% (the authors' edit, Takehi et al.)
#[test]
fn the_authors_edit_of_6_073_weights_is_3_5_percent() -> Result<(), Error> {
    assert_eq!(percent(6_073, 171_664, 1)?, Rational::new(35, 10)?);
    Ok(())
}

/// Reini: 7,326 of 171,664 is 4.3% (the replication's edit)
#[test]
fn the_replications_edit_of_7_326_weights_is_4_3_percent() -> Result<(), Error> {
    assert_eq!(percent(7_326, 171_664, 1)?, Rational::new(43, 10)?);
    Ok(())
}
