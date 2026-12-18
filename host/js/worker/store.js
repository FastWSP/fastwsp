// The store: fastwsp's values kept as their bytes, each in a file named by its digest, in a folder of the browser's
// private file system for the origin (OPFS) or of any directory handle of the same shape.
//
// A value of the core has one canonical form: `bytes()`, a reader that takes back only that form (`Type.read`), and
// `digest()`, the SHA-256 of the bytes. So a file's name says what it must hold, and every read is checked against
// it: a file cut short or changed is refused, never read as something else. Files are written and read through a
// `SyncAccessHandle`, which a browser gives only in a dedicated Worker; where the browser has Web Locks, every use
// of a file holds a lock named for it, so a second tab waits for the first instead of failing.

const HEX = /^[0-9a-f]{64}$/;

/** The bytes a store holds under a digest have another SHA-256: the file was cut short or changed. */
export class DigestMismatch extends Error {
  constructor(digest, got) {
    super(`the bytes stored as ${digest} have the SHA-256 ${got}`);
    this.name = "DigestMismatch";
    this.digest = digest;
    this.got = got;
  }
}

const browser = () => globalThis.navigator;

function digestOf(text) {
  if (typeof text !== "string" || !HEX.test(text)) {
    throw new RangeError(`${JSON.stringify(text)} is not a digest; a digest is 64 lowercase hex digits`);
  }
  return text;
}

function hex(buffer) {
  let out = "";
  for (const byte of new Uint8Array(buffer)) out += byte.toString(16).padStart(2, "0");
  return out;
}

function lock(name, fn) {
  const locks = browser()?.locks;
  return locks ? locks.request(name, fn) : fn();
}

// Refused before anything is written when `more` bytes would pass the quota the browser gives.
async function room(more) {
  const storage = browser()?.storage;
  if (more <= 0 || typeof storage?.estimate !== "function") return;
  const { usage, quota } = await storage.estimate();
  if (typeof usage === "number" && typeof quota === "number" && usage + more > quota) {
    throw new DOMException(`${more} bytes more would pass the quota: ${usage} of ${quota} bytes used`, "QuotaExceededError");
  }
}

async function absent(promise) {
  try {
    return await promise;
  } catch (error) {
    if (error?.name === "NotFoundError") return null;
    throw error;
  }
}

/** Values kept by their digests in one folder. */
export class Store {
  #folder;
  #subtle;
  #spent;

  constructor(name, folder, subtle, spent) {
    this.name = name;
    this.#folder = folder;
    this.#subtle = subtle;
    this.#spent = spent;
    Object.freeze(this);
  }

  async #timed(fn) {
    const started = performance.now();
    try {
      return await fn();
    } finally {
      this.#spent.store += performance.now() - started;
    }
  }

  #lock(digest) {
    return `@fastwsp/host store ${this.name}/${digest}`;
  }

  /** Writes `value.bytes()` to the file named by `value.digest()` and gives the digest. A file already of that
   * length is left as it is; a shorter or longer one, as a write cut short leaves, is written again. The quota is
   * checked first where the browser gives it, and nothing is written past it. */
  async put(value) {
    if (typeof value?.bytes !== "function" || typeof value?.digest !== "function") {
      throw new TypeError("a stored value has bytes() and digest(), as every value of fastwsp that reads its bytes back");
    }
    const digest = digestOf(value.digest());
    const bytes = value.bytes();
    if (!(bytes instanceof Uint8Array)) throw new TypeError("a stored value's bytes() gives a Uint8Array");
    return this.#timed(() => lock(this.#lock(digest), async () => {
      const there = await absent(this.#folder.getFileHandle(digest));
      let size = 0;
      if (there !== null) {
        const handle = await there.createSyncAccessHandle();
        try {
          size = await handle.getSize();
        } finally {
          await handle.close();
        }
        if (size === bytes.length) return digest;
      }
      await room(bytes.length - size);
      const file = there ?? await this.#folder.getFileHandle(digest, { create: true });
      const handle = await file.createSyncAccessHandle();
      try {
        await handle.truncate(0);
        const wrote = handle.write(bytes, { at: 0 });
        if (wrote !== bytes.length) throw new Error(`${wrote} of ${bytes.length} bytes of ${digest} were written`);
        await handle.flush();
      } finally {
        await handle.close();
      }
      return digest;
    }));
  }

  /** The bytes stored as `digest`, refused with `DigestMismatch` unless their SHA-256 is the digest; with `read`,
   * the value it makes of them: a class's own `read` (`Block`, `ObservedFold`, `Int8Vectors`, …), or a function of
   * the bytes. A digest not stored is refused with the directory's `NotFoundError`. */
  async get(digest, read) {
    digestOf(digest);
    if (read !== undefined && typeof read !== "function" && typeof read?.read !== "function") {
      throw new TypeError("read is a class with a read(bytes), or a function of the bytes");
    }
    const bytes = await this.#timed(async () => {
      const got = await lock(this.#lock(digest), async () => {
        const file = await this.#folder.getFileHandle(digest);
        const handle = await file.createSyncAccessHandle();
        try {
          const size = await handle.getSize();
          const buffer = new Uint8Array(size);
          const n = handle.read(buffer, { at: 0 });
          if (n !== size) throw new Error(`${n} of ${size} bytes of ${digest} were read`);
          return buffer;
        } finally {
          await handle.close();
        }
      });
      const sha = hex(await this.#subtle().digest("SHA-256", got));
      if (sha !== digest) throw new DigestMismatch(digest, sha);
      return got;
    });
    if (read === undefined) return bytes;
    const started = performance.now();
    try {
      return typeof read.read === "function" ? read.read(bytes) : read(bytes);
    } finally {
      this.#spent.core += performance.now() - started;
    }
  }

  /** Whether a file is stored as `digest`; `get` checks what it holds. */
  async has(digest) {
    digestOf(digest);
    return this.#timed(async () => (await absent(this.#folder.getFileHandle(digest))) !== null);
  }

  /** Removes the file stored as `digest`: true, or false when there was none. */
  async delete(digest) {
    digestOf(digest);
    return this.#timed(() => lock(this.#lock(digest), async () => {
      try {
        await this.#folder.removeEntry(digest);
        return true;
      } catch (error) {
        if (error?.name === "NotFoundError") return false;
        throw error;
      }
    }));
  }

  /** The digests stored, in order. */
  async list() {
    return this.#timed(async () => {
      const names = [];
      for await (const name of this.#folder.keys()) if (HEX.test(name)) names.push(name);
      return names.sort();
    });
  }

  /** Whether the browser keeps the origin's storage from eviction (`navigator.storage.persist()`, asked by the
   * page); null where it cannot say. */
  async persisted() {
    const storage = browser()?.storage;
    return typeof storage?.persisted === "function" ? storage.persisted() : null;
  }
}

/** Opens the store `name`, a folder of `directory`, or of the origin's private file system when none is given. */
export async function open(name = "fastwsp", options = {}, subtle, spent = { core: 0, store: 0 }) {
  if (typeof name !== "string" || name === "" || name === "." || name === ".." || /[/\\]/.test(name)) {
    throw new TypeError(`${JSON.stringify(name)} is not a store's name; a name is a folder's: not empty, no slashes`);
  }
  const { directory } = options ?? {};
  if (directory !== undefined && typeof directory?.getDirectoryHandle !== "function") {
    throw new TypeError("directory is a FileSystemDirectoryHandle, or one of its shape");
  }
  let base = directory;
  if (base === undefined) {
    const storage = browser()?.storage;
    if (typeof storage?.getDirectory !== "function") {
      throw new TypeError("there is no origin private file system here; pass { directory }");
    }
    if (typeof FileSystemFileHandle !== "undefined" && !("createSyncAccessHandle" in FileSystemFileHandle.prototype)) {
      throw new TypeError("a store is opened in a dedicated Worker, where files have createSyncAccessHandle");
    }
    base = await storage.getDirectory();
  }
  const hash = () => {
    const got = typeof subtle === "function" ? subtle() : subtle;
    if (typeof got?.digest !== "function") throw new TypeError("checking a stored value needs Web Crypto's SHA-256");
    return got;
  };
  const started = performance.now();
  const folder = await base.getDirectoryHandle(name, { create: true });
  spent.store += performance.now() - started;
  return new Store(name, folder, hash, spent);
}
