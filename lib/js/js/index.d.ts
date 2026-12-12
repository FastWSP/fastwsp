// The types of @fastwsp/fastwsp: the namespaces of js/api.js over the WebAssembly module's types.
import * as m from "../pkg/fastwsp.js";

/** The version of the fastwsp crate this package was built from. */
export declare const version: string;
/** The name of every error fastwsp throws: each is an `Error` whose `name` is one of these. */
export declare const errorNames: readonly string[];

export declare namespace ground {
  namespace edit {
    const Edit: typeof m.Edit;
    type Edit = m.Edit;
    const apply: typeof m.edit_apply;
    const diff: typeof m.edit_diff;
    const projectOut: typeof m.edit_project_out;
  }
  namespace gate {
    const check: typeof m.gate_check;
    const spotCheck: typeof m.gate_spot_check;
  }
  namespace net {
    const Address: typeof m.Address;
    type Address = m.Address;
    const Network: typeof m.Network;
    type Network = m.Network;
    const decide: typeof m.net_decide;
    const decideOrAbstain: typeof m.net_decide_or_abstain;
    const forward: typeof m.net_forward;
  }
  namespace num {
    const floatError: typeof m.num_float_error;
  }
  namespace seed {
    const Seed: typeof m.Seed;
    type Seed = m.Seed;
  }
  namespace text {
    const length: typeof m.text_length;
    const parse: typeof m.text_parse;
    const render: typeof m.text_render;
  }
}

export declare namespace law {
  namespace table {
    const support: typeof m.table_support;
  }
}

export declare namespace make {
  namespace data {
    const Observed: typeof m.Observed;
    type Observed = m.Observed;
    const Split: typeof m.Split;
    type Split = m.Split;
    const SplitGiven: typeof m.SplitGiven;
    type SplitGiven = m.SplitGiven;
    const Table: typeof m.Table;
    type Table = m.Table;
    const fromPoints: typeof m.data_from_points;
    const fromRule: typeof m.data_from_rule;
    const split: typeof m.data_split;
    const splitGiven: typeof m.data_split_given;
  }
  namespace fault {
    const isInvisible: typeof m.fault_is_invisible;
    const plant: typeof m.fault_plant;
  }
  namespace grow {
    const addSilentInput: typeof m.grow_add_silent_input;
  }
}

export declare namespace know {
  namespace shrink {
    const dropUnheardInput: typeof m.shrink_drop_unheard_input;
  }
}

export declare namespace measure {
  namespace stat {
    const Reply: typeof m.Reply;
    type Reply = m.Reply;
    const SelectiveLean: typeof m.SelectiveLean;
    type SelectiveLean = m.SelectiveLean;
    const SelectiveLeanFold: typeof m.SelectiveLeanFold;
    type SelectiveLeanFold = m.SelectiveLeanFold;
    const SelectiveLeanPaired: typeof m.SelectiveLeanPaired;
    type SelectiveLeanPaired = m.SelectiveLeanPaired;
    const reply: typeof m.stat_reply;
    const selective: typeof m.stat_selective;
    const selectiveLean: typeof m.stat_selective_lean;
    const selectiveLeanPaired: typeof m.stat_selective_lean_paired;
    const selectivePaired: typeof m.stat_selective_paired;
  }
}

export declare namespace host {
  namespace protocol {
    const Record: typeof m.Record;
    type Record = m.Record;
    const order: typeof m.protocol_order;
    const replay: typeof m.protocol_replay;
  }
  namespace task {
    const Task: typeof m.Task;
    type Task = m.Task;
    const score: typeof m.task_score;
    const view: typeof m.task_view;
  }
}
