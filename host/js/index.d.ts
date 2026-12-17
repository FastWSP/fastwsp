// Types of @fastwsp/host. The plan, its sessions, outcomes and record are @fastwsp/fastwsp's own.
import type { host } from "@fastwsp/fastwsp";

type Plan = host.protocol.Plan;
type Session = ReturnType<Plan["start"]>;
type Outcome = ReturnType<Session["submit"]>;
type Record = ReturnType<typeof host.protocol.judge>;

export declare const version: string;

/** One call of a plan, as the plan states it. */
export interface Call {
  readonly index: number;
  readonly repeat: number;
  readonly slot: number;
  readonly position: number;
  readonly arm: string;
  readonly view: string;
  readonly member: string | null;
}

/** What a programmer holds of its call's session; every use throws once the call has ended. */
export declare class Aim {
  private constructor();
  readonly view: Session["view"];
  readonly digest: Session["digest"];
  offer(candidate: Parameters<Session["offer"]>[0]): ReturnType<Session["offer"]>;
  score(ticket: Parameters<Session["score"]>[0]): ReturnType<Session["score"]>;
  readonly calls: Session["calls"];
  readonly remaining: Session["remaining"];
}

/** A call's programmer: its answer, or a promise of it. */
export type Programmer = (call: Call, aim: Aim, signal: AbortSignal) => unknown;

export interface RunOptions {
  /** At most this many calls at once; undefined: every call at once. */
  limit?: number;
  /** At most this many milliseconds for each programmer; undefined: no limit. */
  timeout?: number;
  /** Aborting it ends the run with its reason and no record. */
  signal?: AbortSignal;
}

/** A run's judgement, its outcomes in the plan's order, and the calls whose programmer threw or overran its
 * timeout, as [index, what]: each of them answered nothing. */
export interface Run {
  readonly record: Record;
  readonly outcomes: Outcome[];
  readonly failed: [number, string][];
}

export declare function run(plan: Plan, programmer: Programmer, options?: RunOptions): Promise<Run>;
