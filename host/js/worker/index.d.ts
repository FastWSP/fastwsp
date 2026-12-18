// Types of @fastwsp/host/worker. The core's values are @fastwsp/fastwsp's own.
import type * as Core from "@fastwsp/fastwsp";

export declare const version: string;

/** The module's memory at a moment of the job: `t` milliseconds after the job began, `memory` bytes, or null where
 * the module's memory cannot be read (the core loaded by name in a browser). */
export interface Sample {
  readonly t: number;
  readonly memory: number | null;
}

/** How a job ran. */
export interface Measure {
  /** The core's version. */
  readonly version: string;
  /** Milliseconds: `load`, the core and the job loaded; `core`, inside the calls the job made through `tools.core`;
   * `store`, in its stores; `other`, the rest of the job; `total`, the job from start to end. */
  readonly ms: {
    readonly load: number;
    readonly core: number;
    readonly store: number;
    readonly other: number;
    readonly total: number;
  };
  /** The module's memory in bytes once the core loaded, when the job ended, and the difference; null where it cannot
   * be read. It never shrinks, so `end` is also its peak. */
  readonly memory: {
    readonly load: number | null;
    readonly end: number | null;
    readonly grew: number | null;
  };
  /** At most one sample every `every` milliseconds, and the first and the last. */
  readonly samples: readonly Sample[];
}

export interface RunInWorkerOptions {
  /** The URL of the core's entry module: its `js/web.js` in a browser, `js/node.js` in Node. Left out, the Worker
   * imports `@fastwsp/fastwsp` by name, as a bundler or Node resolves it. */
  core?: string | URL;
  /** Aborting it ends the Worker at once, even inside a synchronous call, and the run rejects with its reason. */
  signal?: AbortSignal;
  /** The fewest milliseconds between two samples; 25 when left out. */
  every?: number;
  /** Buffers of `input` to move into the Worker rather than copy. */
  transfer?: Transferable[];
  /** Each sample, as it arrives. */
  onSample?: (sample: Sample) => void;
  /** Each message the job sends. */
  onMessage?: (message: unknown) => void;
}

/** What a job is given beside its input. */
export interface Tools {
  /** The Worker's one core. */
  readonly fastwsp: typeof Core;
  /** Calls `fn` and counts its time as the core's; a call inside another counts once. */
  core<T>(fn: () => T): T;
  /** A sample of the module's memory now, unless one was taken less than `every` milliseconds ago. */
  sample(): void;
  /** Sends `message` to the page's `onMessage`, moving the buffers in `transfer`. */
  send(message: unknown, transfer?: Transferable[]): void;
  /** Opens a store, its time counted as the store's. */
  openStore(name?: string, options?: StoreOptions): Promise<Store>;
}

/** A job module's default export. Its result is cloned to the page, or moved when it is an `ArrayBuffer` or a typed
 * array that is its whole buffer; a value of the core stays in the Worker, so return its `bytes()`. */
export type Job<I = unknown, R = unknown> = (input: I, tools: Tools) => R | Promise<R>;

/** Runs the default export of the module `job` on `input` in a fresh Worker (a worker thread in Node), ended when the
 * job settles; a relative `job` is read against the page (in Node, the working directory). A job that throws
 * rejects with an error of its name and message. */
export declare function runInWorker<R = unknown>(job: string | URL, input?: unknown, options?: RunInWorkerOptions):
  Promise<{ readonly result: R; readonly measure: Measure }>;

/** A value the store keeps: its canonical bytes, and their SHA-256 in hex. */
export interface Storable {
  bytes(): Uint8Array;
  digest(): string;
}

/** A value of the core read back from its bytes. */
export type Reader<T> = { read(bytes: Uint8Array): T } | ((bytes: Uint8Array) => T);

export interface StoreOptions {
  /** The directory the store's folder is made in; the origin's private file system when left out. */
  directory?: FileSystemDirectoryHandle;
}

/** Values kept by their digests in one folder. */
export interface Store {
  readonly name: string;
  /** Writes the value's bytes to the file named by its digest, and gives the digest. A file already of that length
   * is left as it is; nothing is written past the quota (`QuotaExceededError`). */
  put(value: Storable): Promise<string>;
  /** The bytes stored as `digest`, refused with `DigestMismatch` unless their SHA-256 is the digest. */
  get(digest: string): Promise<Uint8Array>;
  /** The value `read` makes of the bytes stored as `digest`, checked as above. */
  get<T>(digest: string, read: Reader<T>): Promise<T>;
  /** Whether a file is stored as `digest`. */
  has(digest: string): Promise<boolean>;
  /** Removes the file stored as `digest`: true, or false when there was none. */
  delete(digest: string): Promise<boolean>;
  /** The digests stored, in order. */
  list(): Promise<string[]>;
  /** Whether the browser keeps the origin's storage from eviction; null where it cannot say. */
  persisted(): Promise<boolean | null>;
}

/** Opens the store `name` (a folder, "fastwsp" when left out), in a dedicated Worker, where files have
 * `createSyncAccessHandle`. */
export declare function openStore(name?: string, options?: StoreOptions): Promise<Store>;

/** The bytes stored under a digest have another SHA-256. */
export declare class DigestMismatch extends Error {
  readonly name: "DigestMismatch";
  /** The digest asked for. */
  readonly digest: string;
  /** The SHA-256 of the bytes found. */
  readonly got: string;
}
