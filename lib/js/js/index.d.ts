// The types of @fastwsp/fastwsp: the namespaces of js/api.js over the WebAssembly module's types.
import * as m from "../pkg/fastwsp.js";

/** The version of the fastwsp crate this package was built from. */
export declare const version: string;
/** The name of every error fastwsp throws: each is an `Error` whose `name` is one of these. */
export declare const errorNames: readonly string[];

export declare namespace registry {
  type Band = m.Band;
  type Capability = m.Capability;
  type CheckGroup = m.CheckGroup;
  type Stratum = m.Stratum;
  const bands: typeof m.registry_bands;
  const capabilities: typeof m.registry_capabilities;
  const conformance: typeof m.registry_conformance;
  const strata: typeof m.registry_strata;
}

export declare namespace ground {
  namespace align {
    const Overlap: typeof m.Overlap;
    type Overlap = m.Overlap;
    const Script: typeof m.Script;
    type Script = m.Script;
    const SharedRuns: typeof m.SharedRuns;
    type SharedRuns = m.SharedRuns;
    const commonLength: typeof m.align_common_length;
    const commonRuns: typeof m.align_common_runs;
    const diffScript: typeof m.align_diff_script;
    const editDistance: typeof m.align_edit_distance;
    const editScript: typeof m.align_edit_script;
    const errorRate: typeof m.align_error_rate;
    const overlap: typeof m.align_overlap;
  }
  namespace assign {
    const Assignment: typeof m.assign_Assignment;
    type Assignment = m.assign_Assignment;
    const Matching: typeof m.assign_Matching;
    type Matching = m.assign_Matching;
    const cheapest: typeof m.assign_cheapest;
    const cheapestBytes: typeof m.assign_cheapest_bytes;
    const cheapestDigest: typeof m.assign_cheapest_digest;
    const cheapestRead: typeof m.assign_cheapest_read;
    const matching: typeof m.assign_matching;
    const verifyCheapest: typeof m.assign_verify_cheapest;
    const verifyMatching: typeof m.assign_verify_matching;
  }
  namespace bits {
    const Bits: typeof m.Bits;
    type Bits = m.Bits;
  }
  namespace block {
    const Block: typeof m.Block;
    type Block = m.Block;
  }
  namespace edit {
    const Edit: typeof m.Edit;
    type Edit = m.Edit;
    const apply: typeof m.edit_apply;
    const diff: typeof m.edit_diff;
    const projectOut: typeof m.edit_project_out;
  }
  namespace fact {
    const Store: typeof m.fact_Store;
    type Store = m.fact_Store;
    const findingsBytes: typeof m.fact_findings_bytes;
    const findingsDigest: typeof m.fact_findings_digest;
    const merge: typeof m.fact_merge;
    const verify: typeof m.fact_verify;
    const verifyMerge: typeof m.fact_verify_merge;
  }
  namespace gate {
    const check: typeof m.gate_check;
    const spotCheck: typeof m.gate_spot_check;
  }
  namespace graph {
    const Components: typeof m.Components;
    type Components = m.Components;
    const ComponentsFold: typeof m.ComponentsFold;
    type ComponentsFold = m.ComponentsFold;
    const Propagated: typeof m.Propagated;
    type Propagated = m.Propagated;
    const Rows: typeof m.Rows;
    type Rows = m.Rows;
    const StrongComponents: typeof m.StrongComponents;
    type StrongComponents = m.StrongComponents;
    const components: typeof m.graph_components;
    const componentsCheck: typeof m.graph_components_check;
    const propagate: typeof m.graph_propagate;
    const rowsDigest: typeof m.graph_rows_digest;
    const rowsRead: typeof m.graph_rows_read;
    const rowsRecord: typeof m.graph_rows_record;
    const strongCheck: typeof m.graph_strong_check;
    const strongComponents: typeof m.graph_strong_components;
  }
  namespace lex {
    const LogLikelihood: typeof m.LogLikelihood;
    type LogLikelihood = m.LogLikelihood;
    const Pieces: typeof m.Pieces;
    type Pieces = m.Pieces;
    const PunktContext: typeof m.PunktContext;
    type PunktContext = m.PunktContext;
    const PunktContextFold: typeof m.PunktContextFold;
    type PunktContextFold = m.PunktContextFold;
    const PunktFold: typeof m.PunktFold;
    type PunktFold = m.PunktFold;
    type PunktMark = m.PunktMark;
    type PunktType = m.PunktType;
    type PunktTypes = m.PunktTypes;
    const Splitter: typeof m.Splitter;
    type Splitter = m.Splitter;
    const SuffixRules: typeof m.SuffixRules;
    type SuffixRules = m.SuffixRules;
    const TermMap: typeof m.TermMap;
    type TermMap = m.TermMap;
    const Tiling: typeof m.Tiling;
    type Tiling = m.Tiling;
    const Vocabulary: typeof m.Vocabulary;
    type Vocabulary = m.Vocabulary;
    const blockScores: typeof m.lex_block_scores;
    const fnv1a64: typeof m.lex_fnv1a64;
    const hashedCounts: typeof m.lex_hashed_counts;
    const logLikelihood: typeof m.lex_log_likelihood;
    const pairLikelihood: typeof m.lex_pair_likelihood;
    const punktContextFoldBytes: typeof m.lex_punkt_context_fold_bytes;
    const punktContextFoldDigest: typeof m.lex_punkt_context_fold_digest;
    const punktContextFoldRead: typeof m.lex_punkt_context_fold_read;
    const punktFoldBytes: typeof m.lex_punkt_fold_bytes;
    const punktFoldDigest: typeof m.lex_punkt_fold_digest;
    const punktFoldRead: typeof m.lex_punkt_fold_read;
    const punktMarks: typeof m.lex_punkt_marks;
    const punktTypes: typeof m.lex_punkt_types;
    const tile: typeof m.lex_tile;
  }
  namespace logic {
    const canonical: typeof m.logic_canonical;
    const clauses: typeof m.logic_clauses;
    const digest: typeof m.logic_digest;
    const rows: typeof m.logic_rows;
    const value: typeof m.logic_value;
  }
  namespace lp {
    const feasible: typeof m.lp_feasible;
    const feasibleBytes: typeof m.lp_feasible_bytes;
    const feasibleDigest: typeof m.lp_feasible_digest;
    const feasibleRead: typeof m.lp_feasible_read;
    const maximize: typeof m.lp_maximize;
    const verify: typeof m.lp_verify;
    const verifyFeasible: typeof m.lp_verify_feasible;
  }
  namespace net {
    const Address: typeof m.Address;
    type Address = m.Address;
    const Network: typeof m.Network;
    type Network = m.Network;
    const decide: typeof m.net_decide;
    const decideOrAbstain: typeof m.net_decide_or_abstain;
    const decideOrAbstainAmong: typeof m.net_decide_or_abstain_among;
    const forward: typeof m.net_forward;
    const Scaled: typeof m.Scaled;
    type Scaled = m.Scaled;
    const scaled: typeof m.net_scaled;
  }
  namespace num {
    const ExpBelow: typeof m.num_ExpBelow;
    type ExpBelow = m.num_ExpBelow;
    const ExpFixed: typeof m.num_ExpFixed;
    type ExpFixed = m.num_ExpFixed;
    const Interval: typeof m.Interval;
    type Interval = m.Interval;
    const Rational: typeof m.Rational;
    type Rational = m.Rational;
    const Shown: typeof m.num_Shown;
    type Shown = m.num_Shown;
    const cosFixed: typeof m.num_cos_fixed;
    const expBelow: typeof m.num_exp_below;
    const expFixed: typeof m.num_exp_fixed;
    const floatError: typeof m.num_float_error;
    const log2Fixed: typeof m.num_log2_fixed;
    const verifyExpBelow: typeof m.num_verify_exp_below;
    const verifyExpFixed: typeof m.num_verify_exp_fixed;
    const verifyReading: typeof m.num_verify_reading;
  }
  namespace pattern {
    const Automaton: typeof m.pattern_Automaton;
    type Automaton = m.pattern_Automaton;
    const Pattern: typeof m.pattern_Pattern;
    type Pattern = m.pattern_Pattern;
    const checkSpans: typeof m.pattern_check_spans;
    const simulate: typeof m.pattern_simulate;
  }
  namespace scan {
    const Matcher: typeof m.scan_Matcher;
    type Matcher = m.scan_Matcher;
    const Names: typeof m.scan_Names;
    type Names = m.scan_Names;
    const ScanState: typeof m.ScanState;
    type ScanState = m.ScanState;
    const hitsBytes: typeof m.scan_hits_bytes;
    const hitsDigest: typeof m.scan_hits_digest;
    const verify: typeof m.scan_verify;
  }
  namespace pick {
    const Decision: typeof m.pick_Decision;
    type Decision = m.pick_Decision;
    const Rule: typeof m.pick_Rule;
    type Rule = m.pick_Rule;
    const Shares: typeof m.pick_Shares;
    type Shares = m.pick_Shares;
    const apportion: typeof m.pick_apportion;
    const decide: typeof m.pick_decide;
    const verifyDecision: typeof m.pick_verify_decision;
    const verifyShares: typeof m.pick_verify_shares;
  }
  namespace seed {
    const Choice: typeof m.seed_Choice;
    type Choice = m.seed_Choice;
    const Rounded: typeof m.seed_Rounded;
    type Rounded = m.seed_Rounded;
    const Seed: typeof m.Seed;
    type Seed = m.Seed;
    const choose: typeof m.seed_choose;
    const roundOnto: typeof m.seed_round_onto;
    const verifyChoice: typeof m.seed_verify_choice;
    const verifyRounded: typeof m.seed_verify_rounded;
  }
  namespace span {
    const Cover: typeof m.Cover;
    type Cover = m.Cover;
    const Forest: typeof m.Forest;
    type Forest = m.Forest;
    const Nesting: typeof m.Nesting;
    type Nesting = m.Nesting;
    type Run = m.span_Run;
    const Span: typeof m.Span;
    type Span = m.Span;
    const UnitIndex: typeof m.UnitIndex;
    type UnitIndex = m.UnitIndex;
    const checkCover: typeof m.span_check_cover;
    const checkIndex: typeof m.span_check_index;
    const checkNesting: typeof m.span_check_nesting;
    const cover: typeof m.span_cover;
    const nest: typeof m.span_nest;
  }
  namespace tally {
    const Association: typeof m.tally_Association;
    type Association = m.tally_Association;
    const HeavyFold: typeof m.HeavyFold;
    type HeavyFold = m.HeavyFold;
    const PairFold: typeof m.PairFold;
    type PairFold = m.PairFold;
    const checkAssociation: typeof m.tally_check_association;
    const checkEnclosure: typeof m.tally_check_enclosure;
    const checkHeavy: typeof m.tally_check_heavy;
    const checkPairs: typeof m.tally_check_pairs;
    const order: typeof m.tally_order;
  }
  namespace text {
    const length: typeof m.text_length;
    const parse: typeof m.text_parse;
    const render: typeof m.text_render;
  }
  namespace token {
    const NameRules: typeof m.NameRules;
    type NameRules = m.NameRules;
    const Tokens: typeof m.Tokens;
    type Tokens = m.Tokens;
    const checkName: typeof m.token_check_name;
    const checkSentences: typeof m.token_check_sentences;
    const checkWords: typeof m.token_check_words;
    const name: typeof m.token_name;
    const nameWords: typeof m.token_name_words;
    const sentences: typeof m.token_sentences;
    const words: typeof m.token_words;
  }
  namespace vec {
    const Int16Vectors: typeof m.Int16Vectors;
    type Int16Vectors = m.Int16Vectors;
    const Int8Vectors: typeof m.Int8Vectors;
    type Int8Vectors = m.Int8Vectors;
    const Meeting: typeof m.vec_Meeting;
    type Meeting = m.vec_Meeting;
    const Space: typeof m.vec_Space;
    type Space = m.vec_Space;
    const meet: typeof m.vec_meet;
    const verifyMeeting: typeof m.vec_verify_meeting;
  }
  namespace wide {
    const DigitDivision: typeof m.wide_DigitDivision;
    type DigitDivision = m.wide_DigitDivision;
    const Division: typeof m.wide_Division;
    type Division = m.wide_Division;
    const Elimination: typeof m.wide_Elimination;
    type Elimination = m.wide_Elimination;
    const Matrix: typeof m.wide_Matrix;
    type Matrix = m.wide_Matrix;
    const Root: typeof m.wide_Root;
    type Root = m.wide_Root;
    const Solution: typeof m.wide_Solution;
    type Solution = m.wide_Solution;
    const WideInteger: typeof m.WideInteger;
    type WideInteger = m.WideInteger;
    const WideRational: typeof m.WideRational;
    type WideRational = m.WideRational;
    const checkDivision: typeof m.wide_check_division;
    const checkDivisionRounded: typeof m.wide_check_division_rounded;
    const checkEnclosure: typeof m.wide_check_enclosure;
    const checkF64: typeof m.wide_check_f64;
    const checkF64Exact: typeof m.wide_check_f64_exact;
    const checkFloatError: typeof m.wide_check_float_error;
    const checkFloatSteps: typeof m.wide_check_float_steps;
    const checkFraction: typeof m.wide_check_fraction;
    const checkNearest: typeof m.wide_check_nearest;
    const checkNearestExact: typeof m.wide_check_nearest_exact;
    const checkRoot: typeof m.wide_check_root;
    const checkRounded: typeof m.wide_check_rounded;
    const checkWhole: typeof m.wide_check_whole;
    const divideDigits: typeof m.wide_divide_digits;
    const eliminate: typeof m.wide_eliminate;
    const f64Of: typeof m.wide_f64_of;
    const floatError: typeof m.wide_float_error;
    const floatSteps: typeof m.wide_float_steps;
    const nearestF64Of: typeof m.wide_nearest_f64_of;
    const roundOf: typeof m.wide_round_of;
    const solve: typeof m.wide_solve;
    const verifyElimination: typeof m.wide_verify_elimination;
    const verifySolution: typeof m.wide_verify_solution;
    const wholeOf: typeof m.wide_whole_of;
  }
}

export declare namespace law {
  namespace count {
    const compiledSize: typeof m.count_compiled_size;
    const editShare: typeof m.count_edit_share;
    const editSize: typeof m.count_edit_size;
    const params: typeof m.count_params;
    const roundingShift: typeof m.count_rounding_shift;
    const signature: typeof m.count_signature;
  }
  namespace sym {
    const canonical: typeof m.sym_canonical;
    const flip: typeof m.sym_flip;
    const permute: typeof m.sym_permute;
    const rescale: typeof m.sym_rescale;
    const symmetricCopy: typeof m.sym_symmetric_copy;
  }
  namespace table {
    const AgreementFold: typeof m.AgreementFold;
    type AgreementFold = m.AgreementFold;
    const SupportFold: typeof m.SupportFold;
    type SupportFold = m.SupportFold;
    const agreement: typeof m.table_agreement;
    const majorityFloor: typeof m.table_majority_floor;
    const sameFunction: typeof m.table_same_function;
    const support: typeof m.table_support;
    const tabulate: typeof m.table_tabulate;
  }
}

export declare namespace make {
  namespace build {
    const Recipe: typeof m.Recipe;
    type Recipe = m.Recipe;
    const compileRules: typeof m.build_compile_rules;
    const compileSymmetric: typeof m.build_compile_symmetric;
    const compileTruthTable: typeof m.build_compile_truth_table;
    const conj: typeof m.build_conj;
    const curve: typeof m.build_curve;
    const disj: typeof m.build_disj;
    const neg: typeof m.build_neg;
    const parity: typeof m.build_parity;
    const priority: typeof m.build_priority;
    const priorityLayer: typeof m.build_priority_layer;
    const realize: typeof m.build_realize;
    const softStep: typeof m.build_soft_step;
    const step: typeof m.build_step;
    const xor: typeof m.build_xor;
  }
  namespace concept {
    const Basis: typeof m.concept_Basis;
    type Basis = m.concept_Basis;
    const Context: typeof m.concept_Context;
    type Context = m.concept_Context;
    const Listing: typeof m.concept_Listing;
    type Listing = m.concept_Listing;
    const concepts: typeof m.concept_concepts;
    const implications: typeof m.concept_implications;
    const nextIntent: typeof m.concept_next_intent;
    const verifyBasis: typeof m.concept_verify_basis;
    const verifyListing: typeof m.concept_verify_listing;
  }
  namespace data {
    const BayesPrefix: typeof m.BayesPrefix;
    type BayesPrefix = m.BayesPrefix;
    const Draws: typeof m.Draws;
    type Draws = m.Draws;
    const Lookup: typeof m.Lookup;
    type Lookup = m.Lookup;
    const NaiveBayesFold: typeof m.NaiveBayesFold;
    type NaiveBayesFold = m.NaiveBayesFold;
    const Observed: typeof m.Observed;
    type Observed = m.Observed;
    const ObservedFold: typeof m.ObservedFold;
    type ObservedFold = m.ObservedFold;
    const Split: typeof m.Split;
    type Split = m.Split;
    const SplitGiven: typeof m.SplitGiven;
    type SplitGiven = m.SplitGiven;
    const Table: typeof m.Table;
    type Table = m.Table;
    const bayesPrefix: typeof m.data_bayes_prefix;
    const checkEveryDraw: typeof m.data_check_every_draw;
    const featureTwin: typeof m.data_feature_twin;
    const fromPoints: typeof m.data_from_points;
    const fromRule: typeof m.data_from_rule;
    const relabelTwin: typeof m.data_relabel_twin;
    const split: typeof m.data_split;
    const splitGiven: typeof m.data_split_given;
    const verifyBayesPrefix: typeof m.data_verify_bayes_prefix;
  }
  namespace fault {
    const isInvisible: typeof m.fault_is_invisible;
    const plant: typeof m.fault_plant;
  }
  namespace grow {
    const addIdentityLayer: typeof m.grow_add_identity_layer;
    const addNearIdentityLayer: typeof m.grow_add_near_identity_layer;
    const addSilentInput: typeof m.grow_add_silent_input;
    const addSilentUnit: typeof m.grow_add_silent_unit;
    const splitUnit: typeof m.grow_split_unit;
  }
}

export declare namespace know {
  namespace bound {
    const complete: typeof m.bound_complete;
    const decisionSafe: typeof m.bound_decision_safe;
    const interval: typeof m.bound_interval;
    const linear: typeof m.bound_linear;
    const query: typeof m.bound_query;
    const unitStatus: typeof m.bound_unit_status;
    const verify: typeof m.bound_verify;
  }
  namespace infer {
    const HornClosure: typeof m.HornClosure;
    type HornClosure = m.HornClosure;
    const HornRules: typeof m.HornRules;
    type HornRules = m.HornRules;
    const hornCheck: typeof m.infer_horn_check;
    const hornClosure: typeof m.infer_horn_closure;
  }
  namespace read {
    const RuleList: typeof m.RuleList;
    type RuleList = m.RuleList;
    const byPosition: typeof m.read_by_position;
    const byStructure: typeof m.read_by_structure;
    const general: typeof m.read_general;
    const grade: typeof m.read_grade;
    const smallest: typeof m.read_smallest;
  }
  namespace shrink {
    const dropDead: typeof m.shrink_drop_dead;
    const dropIdentityLayers: typeof m.shrink_drop_identity_layers;
    const dropUnheard: typeof m.shrink_drop_unheard;
    const dropUnheardInput: typeof m.shrink_drop_unheard_input;
    const mergeDuplicates: typeof m.shrink_merge_duplicates;
  }
}

export declare namespace measure {
  namespace ledger {
    const Chain: typeof m.Chain;
    type Chain = m.Chain;
    const Claim: typeof m.Claim;
    type Claim = m.Claim;
    const Exposure: typeof m.Exposure;
    type Exposure = m.Exposure;
    const Ledger: typeof m.Ledger;
    type Ledger = m.Ledger;
    const Ruling: typeof m.Ruling;
    type Ruling = m.Ruling;
    const Session: typeof m.Session;
    type Session = m.Session;
    const Succession: typeof m.Succession;
    type Succession = m.Succession;
    const exposure: typeof m.ledger_exposure;
    const firstBreak: typeof m.ledger_first_break;
    const inForce: typeof m.ledger_in_force;
    const replay: typeof m.ledger_replay;
    const sha256: typeof m.ledger_sha256;
    const verifyClaim: typeof m.ledger_verify_claim;
    const verifyExposure: typeof m.ledger_verify_exposure;
    const verifyInForce: typeof m.ledger_verify_in_force;
  }
  namespace oracle {
    const Aim: typeof m.Aim;
    type Aim = m.Aim;
    const Batch: typeof m.Batch;
    type Batch = m.Batch;
    const Budget: typeof m.Budget;
    type Budget = m.Budget;
    const Host: typeof m.Host;
    type Host = m.Host;
    const Run: typeof m.Run;
    type Run = m.Run;
    const Ticket: typeof m.Ticket;
    type Ticket = m.Ticket;
    const rescoreExact: typeof m.oracle_rescore_exact;
  }
  namespace rank {
    const AveragePrecision: typeof m.AveragePrecision;
    type AveragePrecision = m.AveragePrecision;
    const Collection: typeof m.Collection;
    type Collection = m.Collection;
    const Match: typeof m.Match;
    type Match = m.Match;
    const PageRank: typeof m.PageRank;
    type PageRank = m.PageRank;
    const averagePrecision: typeof m.rank_average_precision;
    const bestMatch: typeof m.rank_best_match;
    const collectionBytes: typeof m.rank_collection_bytes;
    const collectionDigest: typeof m.rank_collection_digest;
    const collectionRead: typeof m.rank_collection_read;
    const cumulatedGain: typeof m.rank_cumulated_gain;
    const discountedCumulatedGain: typeof m.rank_discounted_cumulated_gain;
    const matchSlack: typeof m.rank_match_slack;
    const matchTerms: typeof m.rank_match_terms;
    const normalizedCumulatedGain: typeof m.rank_normalized_cumulated_gain;
    const normalizedDiscountedCumulatedGain: typeof m.rank_normalized_discounted_cumulated_gain;
    const pagerank: typeof m.rank_pagerank;
    const precisionAtK: typeof m.rank_precision_at_k;
    const verifyMatch: typeof m.rank_verify_match;
  }
  namespace score {
    const ClassCounts: typeof m.ClassCounts;
    type ClassCounts = m.ClassCounts;
    const ClassMean: typeof m.ClassMean;
    type ClassMean = m.ClassMean;
    const Confusion: typeof m.Confusion;
    type Confusion = m.Confusion;
    const PairsFold: typeof m.PairsFold;
    type PairsFold = m.PairsFold;
    const PairsInOrder: typeof m.PairsInOrder;
    type PairsInOrder = m.PairsInOrder;
    const checkConfusion: typeof m.score_check_confusion;
    const checkPairs: typeof m.score_check_pairs;
    const confusion: typeof m.score_confusion;
    const pairsInOrder: typeof m.score_pairs_in_order;
  }
  namespace sample {
    const Proportion: typeof m.sample_Proportion;
    type Proportion = m.sample_Proportion;
    const Quantile: typeof m.sample_Quantile;
    type Quantile = m.sample_Quantile;
    const checkProportion: typeof m.sample_check_proportion;
    const checkQuantile: typeof m.sample_check_quantile;
    const proportion: typeof m.sample_proportion;
    const proportionAtLeast: typeof m.sample_proportion_at_least;
    const quantile: typeof m.sample_quantile;
  }
  namespace stat {
    const BlockTest: typeof m.BlockTest;
    type BlockTest = m.BlockTest;
    const Choice: typeof m.Choice;
    type Choice = m.Choice;
    const ChoiceFold: typeof m.ChoiceFold;
    type ChoiceFold = m.ChoiceFold;
    const Evidence: typeof m.Evidence;
    type Evidence = m.Evidence;
    const Gains: typeof m.Gains;
    type Gains = m.Gains;
    const InformationGain: typeof m.InformationGain;
    type InformationGain = m.InformationGain;
    const InterCoder: typeof m.InterCoder;
    type InterCoder = m.InterCoder;
    const InterCoderFold: typeof m.InterCoderFold;
    type InterCoderFold = m.InterCoderFold;
    const ManyCoders: typeof m.ManyCoders;
    type ManyCoders = m.ManyCoders;
    const ManyCodersFold: typeof m.ManyCodersFold;
    type ManyCodersFold = m.ManyCodersFold;
    const McNemar: typeof m.McNemar;
    type McNemar = m.McNemar;
    const SegmentProbes: typeof m.SegmentProbes;
    type SegmentProbes = m.SegmentProbes;
    const PValue: typeof m.PValue;
    type PValue = m.PValue;
    const Permutations: typeof m.Permutations;
    type Permutations = m.Permutations;
    const Reply: typeof m.Reply;
    type Reply = m.Reply;
    const SelectiveFold: typeof m.SelectiveFold;
    type SelectiveFold = m.SelectiveFold;
    const SelectiveLean: typeof m.SelectiveLean;
    type SelectiveLean = m.SelectiveLean;
    const SelectiveLeanFold: typeof m.SelectiveLeanFold;
    type SelectiveLeanFold = m.SelectiveLeanFold;
    const SelectiveLeanPaired: typeof m.SelectiveLeanPaired;
    type SelectiveLeanPaired = m.SelectiveLeanPaired;
    const SelectivePairedFold: typeof m.SelectivePairedFold;
    type SelectivePairedFold = m.SelectivePairedFold;
    /** The record `selective` and `SelectiveFold.result` give; a type only, as Rust's `Selective` is a struct. */
    type Selective = m.Selective;
    const SuccessRule: typeof m.SuccessRule;
    type SuccessRule = m.SuccessRule;
    const TwoWay: typeof m.TwoWay;
    type TwoWay = m.TwoWay;
    const TwoWayFold: typeof m.TwoWayFold;
    type TwoWayFold = m.TwoWayFold;
    const above: typeof m.stat_above;
    const blockTest: typeof m.stat_block_test;
    const choose: typeof m.stat_choose;
    const depth: typeof m.stat_depth;
    const gains: typeof m.stat_gains;
    const informationGain: typeof m.stat_information_gain;
    const interCoder: typeof m.stat_inter_coder;
    const segmentProbes: typeof m.stat_segment_probes;
    const judge: typeof m.stat_judge;
    const manyCoders: typeof m.stat_many_coders;
    const mcnemar: typeof m.stat_mcnemar;
    const offer: typeof m.stat_offer;
    const randomPick: typeof m.stat_random_pick;
    const randomPickCases: typeof m.stat_random_pick_cases;
    const reply: typeof m.stat_reply;
    const se: typeof m.stat_se;
    const sePaired: typeof m.stat_se_paired;
    const sePairedVariance: typeof m.stat_se_paired_variance;
    const seVariance: typeof m.stat_se_variance;
    const selectionGain: typeof m.stat_selection_gain;
    const selective: typeof m.stat_selective;
    const selectiveLean: typeof m.stat_selective_lean;
    const selectiveLeanPaired: typeof m.stat_selective_lean_paired;
    const selectivePaired: typeof m.stat_selective_paired;
    const splitGain: typeof m.stat_split_gain;
    const twoWay: typeof m.stat_two_way;
    const verifyBlockTest: typeof m.stat_verify_block_test;
    const verifyManyCoders: typeof m.stat_verify_many_coders;
    const width: typeof m.stat_width;
  }
}

export declare namespace search {
  namespace arm {
    const majority: typeof m.arm_majority;
    const noEdit: typeof m.arm_no_edit;
    const placebo: typeof m.arm_placebo;
    const randomSearch: typeof m.arm_random_search;
    const reference: typeof m.arm_reference;
    const trained: typeof m.arm_trained;
  }
  namespace choose {
    const pick: typeof m.choose_pick;
  }
  namespace repair {
    const averagedPerceptron: typeof m.repair_averaged_perceptron;
    const fromReading: typeof m.repair_from_reading;
    const invisible: typeof m.repair_invisible;
    const invisibleCandidates: typeof m.repair_invisible_candidates;
    const Learned: typeof m.Learned;
    type Learned = m.Learned;
    const perceptron: typeof m.repair_perceptron;
    const visible: typeof m.repair_visible;
    const winnow: typeof m.repair_winnow;
  }
}

export declare namespace host {
  namespace protocol {
    const Plan: typeof m.Plan;
    type Plan = m.Plan;
    const Record: typeof m.Record;
    type Record = m.Record;
    const judge: typeof m.protocol_judge;
    const order: typeof m.protocol_order;
    const plan: typeof m.protocol_plan;
    const replay: typeof m.protocol_replay;
  }
  namespace socket {
    const Outcome: typeof m.Outcome;
    type Outcome = m.Outcome;
    const Reader: typeof m.Reader;
    type Reader = m.Reader;
    const Readings: typeof m.Readings;
    type Readings = m.Readings;
    const Session: typeof m.socket_Session;
    type Session = m.socket_Session;
  }
  namespace task {
    const Task: typeof m.Task;
    type Task = m.Task;
  }
}
