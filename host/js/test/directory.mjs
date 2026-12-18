// A directory in memory, of the shape of the browser's private file system: what a store uses of it and no more.
// A file is open to one access handle at a time, as in the browser; every write is counted, so a test can tell a
// write from none.
const notFound = (name) => new DOMException(`${name} is not there`, "NotFoundError");

class Handle {
  #file;

  constructor(file) {
    this.#file = file;
  }

  #open() {
    if (this.#file === null) throw new DOMException("the handle is closed", "InvalidStateError");
    return this.#file;
  }

  getSize() {
    return this.#open().bytes.length;
  }

  read(buffer, { at = 0 } = {}) {
    const part = this.#open().bytes.subarray(at, at + buffer.length);
    buffer.set(part);
    return part.length;
  }

  write(buffer, { at = 0 } = {}) {
    const file = this.#open();
    const end = at + buffer.length;
    if (end > file.bytes.length) {
      const grown = new Uint8Array(end);
      grown.set(file.bytes);
      file.bytes = grown;
    }
    file.bytes.set(buffer, at);
    file.log.writes += 1;
    return buffer.length;
  }

  truncate(size) {
    const file = this.#open();
    const kept = new Uint8Array(size);
    kept.set(file.bytes.subarray(0, size));
    file.bytes = kept;
  }

  flush() {}

  close() {
    if (this.#file !== null) this.#file.open = false;
    this.#file = null;
  }
}

class MemoryFile {
  bytes = new Uint8Array(0);
  open = false;

  constructor(log) {
    this.log = log;
  }

  async createSyncAccessHandle() {
    if (this.open) throw new DOMException("the file has an open handle", "NoModificationAllowedError");
    this.open = true;
    return new Handle(this);
  }
}

export class MemoryDirectory {
  #entries = new Map();

  constructor(log = { writes: 0 }) {
    this.log = log;
  }

  #get(name, create, Kind) {
    let entry = this.#entries.get(name);
    if (entry === undefined) {
      if (!create) throw notFound(name);
      entry = new Kind(this.log);
      this.#entries.set(name, entry);
    }
    if (!(entry instanceof Kind)) throw new DOMException(`${name} is of another kind`, "TypeMismatchError");
    return entry;
  }

  async getDirectoryHandle(name, { create = false } = {}) {
    return this.#get(name, create, MemoryDirectory);
  }

  async getFileHandle(name, { create = false } = {}) {
    return this.#get(name, create, MemoryFile);
  }

  async removeEntry(name) {
    if (!this.#entries.delete(name)) throw notFound(name);
  }

  async *keys() {
    yield* this.#entries.keys();
  }
}
