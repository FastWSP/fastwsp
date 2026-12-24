// The namespaces of @fastwsp/fastwsp. Each name sits where the Python package has it,
// fastwsp.<stratum>.<module>.<name>, written in camelCase. This file only places names: the work
// is done in the WebAssembly module (src/lib.rs), the same as in the Python package.
import * as m from "../pkg/fastwsp.js";

const frozen = (tree) => {
  for (const v of Object.values(tree)) {
    if (v && typeof v === "object") frozen(v);
  }
  return Object.freeze(tree);
};

export const ground = frozen({
  align: { Script: m.Script, commonLength: m.align_common_length, diffScript: m.align_diff_script,
    editDistance: m.align_edit_distance, editScript: m.align_edit_script, errorRate: m.align_error_rate },
  bits: { Bits: m.Bits },
  block: { Block: m.Block },
  edit: { Edit: m.Edit, apply: m.edit_apply, diff: m.edit_diff, projectOut: m.edit_project_out },
  gate: { check: m.gate_check, spotCheck: m.gate_spot_check },
  graph: { Propagated: m.Propagated, Rows: m.Rows, propagate: m.graph_propagate },
  lex: { LogLikelihood: m.LogLikelihood, Pieces: m.Pieces, PunktContext: m.PunktContext,
    PunktContextFold: m.PunktContextFold, PunktFold: m.PunktFold, Splitter: m.Splitter,
    SuffixRules: m.SuffixRules, TermMap: m.TermMap, Tiling: m.Tiling, Vocabulary: m.Vocabulary,
    blockScores: m.lex_block_scores, fnv1a64: m.lex_fnv1a64, hashedCounts: m.lex_hashed_counts,
    logLikelihood: m.lex_log_likelihood, pairLikelihood: m.lex_pair_likelihood, punktMarks: m.lex_punkt_marks,
    punktTypes: m.lex_punkt_types, tile: m.lex_tile },
  lp: { maximize: m.lp_maximize, verify: m.lp_verify },
  net: { Address: m.Address, Network: m.Network, decide: m.net_decide, decideOrAbstain: m.net_decide_or_abstain,
    decideOrAbstainAmong: m.net_decide_or_abstain_among, forward: m.net_forward, Scaled: m.Scaled,
    scaled: m.net_scaled },
  num: { Interval: m.Interval, Rational: m.Rational, cosFixed: m.num_cos_fixed, floatError: m.num_float_error,
    log2Fixed: m.num_log2_fixed },
  seed: { Seed: m.Seed },
  text: { length: m.text_length, parse: m.text_parse, render: m.text_render },
  vec: { Int8Vectors: m.Int8Vectors },
});

export const law = frozen({
  count: {
    compiledSize: m.count_compiled_size,
    editShare: m.count_edit_share,
    editSize: m.count_edit_size,
    params: m.count_params,
    roundingShift: m.count_rounding_shift,
    signature: m.count_signature,
  },
  sym: {
    canonical: m.sym_canonical,
    flip: m.sym_flip,
    permute: m.sym_permute,
    rescale: m.sym_rescale,
    symmetricCopy: m.sym_symmetric_copy,
  },
  table: {
    AgreementFold: m.AgreementFold,
    SupportFold: m.SupportFold,
    agreement: m.table_agreement,
    majorityFloor: m.table_majority_floor,
    sameFunction: m.table_same_function,
    support: m.table_support,
    tabulate: m.table_tabulate,
  },
});

export const make = frozen({
  build: {
    Recipe: m.Recipe,
    compileRules: m.build_compile_rules,
    compileSymmetric: m.build_compile_symmetric,
    compileTruthTable: m.build_compile_truth_table,
    conj: m.build_conj,
    curve: m.build_curve,
    disj: m.build_disj,
    neg: m.build_neg,
    parity: m.build_parity,
    priority: m.build_priority,
    priorityLayer: m.build_priority_layer,
    realize: m.build_realize,
    softStep: m.build_soft_step,
    step: m.build_step,
    xor: m.build_xor,
  },
  data: {
    Draws: m.Draws,
    Lookup: m.Lookup,
    NaiveBayesFold: m.NaiveBayesFold,
    Observed: m.Observed,
    ObservedFold: m.ObservedFold,
    Split: m.Split,
    SplitGiven: m.SplitGiven,
    Table: m.Table,
    checkEveryDraw: m.data_check_every_draw,
    featureTwin: m.data_feature_twin,
    fromPoints: m.data_from_points,
    fromRule: m.data_from_rule,
    relabelTwin: m.data_relabel_twin,
    split: m.data_split,
    splitGiven: m.data_split_given,
  },
  fault: { isInvisible: m.fault_is_invisible, plant: m.fault_plant },
  grow: {
    addIdentityLayer: m.grow_add_identity_layer,
    addNearIdentityLayer: m.grow_add_near_identity_layer,
    addSilentInput: m.grow_add_silent_input,
    addSilentUnit: m.grow_add_silent_unit,
    splitUnit: m.grow_split_unit,
  },
});

export const know = frozen({
  bound: {
    complete: m.bound_complete,
    decisionSafe: m.bound_decision_safe,
    interval: m.bound_interval,
    linear: m.bound_linear,
    query: m.bound_query,
    unitStatus: m.bound_unit_status,
    verify: m.bound_verify,
  },
  read: {
    RuleList: m.RuleList,
    byPosition: m.read_by_position,
    byStructure: m.read_by_structure,
    general: m.read_general,
    grade: m.read_grade,
    smallest: m.read_smallest,
  },
  shrink: {
    dropDead: m.shrink_drop_dead,
    dropIdentityLayers: m.shrink_drop_identity_layers,
    dropUnheard: m.shrink_drop_unheard,
    dropUnheardInput: m.shrink_drop_unheard_input,
    mergeDuplicates: m.shrink_merge_duplicates,
  },
});

export const measure = frozen({
  ledger: {
    Chain: m.Chain,
    Ledger: m.Ledger,
    Session: m.Session,
    firstBreak: m.ledger_first_break,
    replay: m.ledger_replay,
    sha256: m.ledger_sha256,
  },
  oracle: { Aim: m.Aim, Batch: m.Batch, Budget: m.Budget, Host: m.Host, Run: m.Run, Ticket: m.Ticket,
    rescoreExact: m.oracle_rescore_exact },
  rank: {
    AveragePrecision: m.AveragePrecision,
    Collection: m.Collection,
    PageRank: m.PageRank,
    averagePrecision: m.rank_average_precision,
    cumulatedGain: m.rank_cumulated_gain,
    discountedCumulatedGain: m.rank_discounted_cumulated_gain,
    normalizedCumulatedGain: m.rank_normalized_cumulated_gain,
    normalizedDiscountedCumulatedGain: m.rank_normalized_discounted_cumulated_gain,
    pagerank: m.rank_pagerank,
    precisionAtK: m.rank_precision_at_k,
  },
  stat: {
    Choice: m.Choice,
    ChoiceFold: m.ChoiceFold,
    Evidence: m.Evidence,
    Gains: m.Gains,
    InformationGain: m.InformationGain,
    InterCoder: m.InterCoder,
    InterCoderFold: m.InterCoderFold,
    McNemar: m.McNemar,
    SegmentProbes: m.SegmentProbes,
    PValue: m.PValue,
    Permutations: m.Permutations,
    Reply: m.Reply,
    SelectiveFold: m.SelectiveFold,
    SelectiveLean: m.SelectiveLean,
    SelectiveLeanFold: m.SelectiveLeanFold,
    SelectiveLeanPaired: m.SelectiveLeanPaired,
    SelectivePairedFold: m.SelectivePairedFold,
    SuccessRule: m.SuccessRule,
    TwoWay: m.TwoWay,
    TwoWayFold: m.TwoWayFold,
    above: m.stat_above,
    choose: m.stat_choose,
    depth: m.stat_depth,
    gains: m.stat_gains,
    informationGain: m.stat_information_gain,
    interCoder: m.stat_inter_coder,
    segmentProbes: m.stat_segment_probes,
    judge: m.stat_judge,
    mcnemar: m.stat_mcnemar,
    offer: m.stat_offer,
    randomPick: m.stat_random_pick,
    randomPickCases: m.stat_random_pick_cases,
    reply: m.stat_reply,
    se: m.stat_se,
    sePaired: m.stat_se_paired,
    sePairedVariance: m.stat_se_paired_variance,
    seVariance: m.stat_se_variance,
    selectionGain: m.stat_selection_gain,
    selective: m.stat_selective,
    selectiveLean: m.stat_selective_lean,
    selectiveLeanPaired: m.stat_selective_lean_paired,
    selectivePaired: m.stat_selective_paired,
    splitGain: m.stat_split_gain,
    twoWay: m.stat_two_way,
    width: m.stat_width,
  },
});

export const search = frozen({
  arm: {
    majority: m.arm_majority,
    noEdit: m.arm_no_edit,
    placebo: m.arm_placebo,
    randomSearch: m.arm_random_search,
    reference: m.arm_reference,
    trained: m.arm_trained,
  },
  choose: { pick: m.choose_pick },
  repair: {
    averagedPerceptron: m.repair_averaged_perceptron,
    fromReading: m.repair_from_reading,
    invisible: m.repair_invisible,
    invisibleCandidates: m.repair_invisible_candidates,
    Learned: m.Learned,
    perceptron: m.repair_perceptron,
    visible: m.repair_visible,
    winnow: m.repair_winnow,
  },
});

export const host = frozen({
  protocol: {
    Plan: m.Plan,
    Record: m.Record,
    judge: m.protocol_judge,
    order: m.protocol_order,
    plan: m.protocol_plan,
    replay: m.protocol_replay,
  },
  socket: { Outcome: m.Outcome, Reader: m.Reader, Readings: m.Readings, Session: m.socket_Session },
  task: { Task: m.Task },
});

export const registry = frozen({
  bands: m.registry_bands,
  capabilities: m.registry_capabilities,
  conformance: m.registry_conformance,
  strata: m.registry_strata,
});
