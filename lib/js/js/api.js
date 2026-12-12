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
  edit: { Edit: m.Edit, apply: m.edit_apply, diff: m.edit_diff, projectOut: m.edit_project_out },
  gate: { check: m.gate_check, spotCheck: m.gate_spot_check },
  net: { Address: m.Address, Network: m.Network, decide: m.net_decide, decideOrAbstain: m.net_decide_or_abstain,
    forward: m.net_forward },
  num: { floatError: m.num_float_error },
  seed: { Seed: m.Seed },
  text: { length: m.text_length, parse: m.text_parse, render: m.text_render },
});

export const law = frozen({
  table: { support: m.table_support },
});

export const make = frozen({
  data: {
    Observed: m.Observed,
    Split: m.Split,
    SplitGiven: m.SplitGiven,
    Table: m.Table,
    fromPoints: m.data_from_points,
    fromRule: m.data_from_rule,
    split: m.data_split,
    splitGiven: m.data_split_given,
  },
  fault: { isInvisible: m.fault_is_invisible, plant: m.fault_plant },
  grow: { addSilentInput: m.grow_add_silent_input },
});

export const know = frozen({
  shrink: { dropUnheardInput: m.shrink_drop_unheard_input },
});

export const measure = frozen({
  stat: {
    Reply: m.Reply,
    SelectiveLean: m.SelectiveLean,
    SelectiveLeanFold: m.SelectiveLeanFold,
    SelectiveLeanPaired: m.SelectiveLeanPaired,
    reply: m.stat_reply,
    selective: m.stat_selective,
    selectiveLean: m.stat_selective_lean,
    selectiveLeanPaired: m.stat_selective_lean_paired,
    selectivePaired: m.stat_selective_paired,
  },
});

export const host = frozen({
  protocol: { Record: m.Record, order: m.protocol_order, replay: m.protocol_replay },
  task: { Task: m.Task, score: m.task_score, view: m.task_view },
});
