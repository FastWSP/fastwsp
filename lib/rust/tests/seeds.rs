//! Every seeded check of the notebook under seeds 0 … 99: the sweep NB §15.2 asks for (L4).
//!
//! A check that draws from a seed is ported as a public function of the seed, `…_under`, in its
//! group's file. This binary includes those files and runs each such function under every seed
//! from 0 to 99, the runs spread over the machine's threads; a claim holds only if it holds under
//! all of them. It has no test harness, so the files' own `#[test]` functions compile away here,
//! and `cargo test` leaves it out. The gate runs it under the `sweep` profile, optimised with the
//! overflow checks and debug assertions of a test build kept on:
//!
//! ```text
//! cargo test --profile sweep --all-features --locked --test seeds
//! ```

use fastwsp::ground::seed::Seed;
use fastwsp::Error;
use std::panic::catch_unwind;
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::thread;

// Each file's tests, and what only they use, compile away here.
#[allow(dead_code, unused_imports)]
#[path = "nb01_count.rs"]
mod nb01_count;
#[allow(dead_code, unused_imports)]
#[path = "nb02_symmetry.rs"]
mod nb02_symmetry;
#[allow(dead_code, unused_imports)]
#[path = "nb04_datasets.rs"]
mod nb04_datasets;
#[allow(dead_code, unused_imports)]
#[path = "nb05_faults.rs"]
mod nb05_faults;
#[allow(dead_code, unused_imports)]
#[path = "nb08_measurement.rs"]
mod nb08_measurement;
#[allow(dead_code, unused_imports)]
#[path = "nb09_cost.rs"]
mod nb09_cost;
#[allow(dead_code, unused_imports)]
#[path = "nb10_text.rs"]
mod nb10_text;
#[allow(dead_code, unused_imports)]
#[path = "nb11_oracle.rs"]
mod nb11_oracle;
#[allow(dead_code, unused_imports)]
#[path = "nb12_arms.rs"]
mod nb12_arms;
#[allow(dead_code, unused_imports)]
#[path = "nb13_reading.rs"]
mod nb13_reading;
#[allow(dead_code, unused_imports)]
#[path = "nb14_protocol.rs"]
mod nb14_protocol;
#[allow(dead_code, unused_imports)]
#[path = "nb15_ledger.rs"]
mod nb15_ledger;

/// The seeds of the sweep.
const SEEDS: std::ops::Range<u64> = 0..100;

/// A seeded claim: it holds under a seed when it returns `Ok` and does not panic.
type Claim = fn(Seed) -> Result<(), Error>;

/// Each seeded claim, named by its group and function.
macro_rules! claims {
    ($($group:ident::$name:ident,)*) => {
        [$((concat!(stringify!($group), "::", stringify!($name)), $group::$name as Claim),)*]
    };
}

const CLAIMS: [(&str, Claim); 66] = claims![
    nb01_count::with_no_feedback_the_programmer_has_the_view_and_nothing_else_under,
    nb02_symmetry::reordering_hidden_units_keeps_the_function_under,
    nb02_symmetry::scaling_a_relu_unit_in_and_out_keeps_the_function_under,
    nb02_symmetry::a_negative_factor_changes_the_function_under,
    nb02_symmetry::a_3_4_4_2_network_has_576_reorderings_under,
    nb02_symmetry::float_mode_stays_within_its_bound_of_exact_mode_under,
    nb02_symmetry::every_layer_at_once_gives_c_times_the_outputs_exactly_in_floats_under,
    nb02_symmetry::every_copy_shares_one_canonical_form_under,
    nb04_datasets::d1_the_reference_is_right_on_all_16_points_under,
    nb04_datasets::d2_the_reference_is_right_on_all_32_points_under,
    nb04_datasets::d6_the_reference_is_right_on_all_256_points_under,
    nb04_datasets::d8_the_reference_reproduces_the_curve_exactly_under,
    nb04_datasets::the_size_law_counts_the_six_compiled_references_under,
    nb04_datasets::the_priority_layer_compiles_all_six_rule_tables_under,
    nb04_datasets::a_report_part_given_from_outside_is_kept_apart_under,
    nb04_datasets::a_table_and_its_parts_are_kept_as_bytes_under,
    nb04_datasets::the_unchanged_reference_scores_0_on_every_label_twin_under,
    nb04_datasets::the_permuted_reference_scores_1_on_its_twin_under,
    nb04_datasets::a_twin_has_the_same_multiset_of_weights_under,
    nb04_datasets::a_split_puts_each_point_in_exactly_one_part_under,
    nb04_datasets::every_part_holds_every_class_and_at_least_16_points_under,
    nb04_datasets::a_table_under_64_points_plays_every_role_whole_under,
    nb04_datasets::a_table_too_small_for_three_parts_is_refused_under,
    nb04_datasets::where_each_parts_points_lie_under,
    nb05_faults::the_six_problems_are_typed_values_under,
    nb05_faults::choosing_one_of_k_keeps_the_best_on_the_select_part_at_no_cost_under,
    nb08_measurement::the_best_of_k_shows_a_gain_that_is_not_there_under,
    nb09_cost::every_compiled_reference_uses_at_most_12_values_under,
    nb09_cost::every_reference_decides_with_a_margin_of_at_least_1_under,
    nb10_text::thirteen_networks_come_back_exactly_from_their_text_under,
    nb10_text::three_decimals_change_every_seventh_by_at_most_0_0005_under,
    nb10_text::the_dense_text_of_every_reference_is_the_shorter_under,
    nb11_oracle::the_oracles_score_is_the_accuracy_on_the_aim_part_under,
    nb11_oracle::a_budget_of_5_gives_5_scores_and_refuses_the_sixth_under,
    nb11_oracle::four_malformed_candidates_are_refused_at_no_cost_under,
    nb11_oracle::the_report_part_is_read_once_under,
    nb11_oracle::the_host_keeps_the_healthy_network_over_a_faulty_one_under,
    nb11_oracle::float_mode_gives_the_same_scores_as_exact_mode_under,
    nb11_oracle::scores_on_fresh_batches_scatter_as_the_law_says_under,
    nb11_oracle::an_arms_run_is_kept_as_bytes_under,
    nb12_arms::the_all_zero_network_scores_the_first_classs_share_under,
    nb12_arms::a_random_edit_of_size_k_changes_exactly_k_weights_under,
    nb12_arms::the_reference_repair_wins_back_everything_under,
    nb12_arms::the_placebo_is_not_a_zero_line_under,
    nb12_arms::every_run_used_exactly_its_budget_under,
    nb12_arms::the_gain_seen_on_batches_exceeds_the_true_gain_under,
    nb12_arms::random_search_recovers_half_or_more_on_two_faults_under,
    nb12_arms::no_run_fully_repairs_an_exchange_under,
    nb12_arms::the_searchs_float_scores_are_the_exact_ones_under,
    nb12_arms::on_the_healthy_network_the_search_changes_nothing_under,
    nb12_arms::the_two_arms_that_fix_the_ends_of_the_scale_spend_no_call_under,
    nb13_reading::each_rule_list_comes_back_exactly_from_its_text_under,
    nb13_reading::each_rule_list_agrees_with_its_reference_under,
    nb13_reading::the_structure_reader_returns_each_compiled_rule_list_under,
    nb13_reading::each_symmetric_copy_has_other_weights_and_the_same_outputs_under,
    nb13_reading::only_the_structure_reader_reads_every_copy_under,
    nb13_reading::the_twins_reading_is_the_rule_list_with_outputs_shifted_under,
    nb13_reading::the_reader_finds_no_rule_list_in_random_weights_under,
    nb13_reading::a_general_reader_reads_what_no_rule_list_wrote_under,
    nb14_protocol::one_run_arms_by_repeats_under,
    nb14_protocol::with_a_budget_the_programmer_may_score_its_candidates_under,
    nb14_protocol::the_recipe_setting_takes_a_recipe_and_nothing_else_under,
    nb14_protocol::the_reader_is_posed_four_networks_in_an_order_drawn_from_the_seed_under,
    nb14_protocol::the_healthy_network_is_the_negative_control_under,
    nb14_protocol::the_trained_arm_spends_no_call_under,
    nb15_ledger::a_sessions_ledger_replays_to_identical_bytes_under,
];

fn main() -> ExitCode {
    let runs: Vec<(usize, u64)> = (0..CLAIMS.len())
        .flat_map(|c| SEEDS.map(move |seed| (c, seed)))
        .collect();
    let next = AtomicUsize::new(0);
    let failures = Mutex::new(Vec::new());
    // One thread a core, but one in all under musl, whose allocator takes one lock for every thread: there
    // the sweep ran 1100 s on four threads and 216 s on one.
    let threads = if cfg!(target_env = "musl") {
        1
    } else {
        thread::available_parallelism().map_or(1, |n| n.get())
    };
    thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some(&(c, seed)) = runs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let (name, claim) = CLAIMS[c];
                    let outcome = match catch_unwind(|| claim(Seed(seed))) {
                        Ok(Ok(())) => continue,
                        Ok(Err(refusal)) => format!("refused: {refusal}"),
                        Err(_) => "an assertion failed (its message is above)".to_string(),
                    };
                    let mut failed = failures.lock().unwrap_or_else(|e| e.into_inner());
                    failed.push((name, seed, outcome));
                }
            });
        }
    });
    let mut failed = failures.into_inner().unwrap_or_else(|e| e.into_inner());
    failed.sort();
    for (name, seed, outcome) in &failed {
        println!("{name} under seed {seed}: {outcome}");
    }
    println!(
        "seeds: {} claims under seeds {} … {}, {} runs, {} failed",
        CLAIMS.len(),
        SEEDS.start,
        SEEDS.end - 1,
        runs.len(),
        failed.len()
    );
    if failed.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
