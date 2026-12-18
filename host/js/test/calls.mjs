// The module start.test.mjs starts with startWorker: what it holds lives from call to call, in its Worker.
const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

export default async function start(input, tools) {
  if (input?.throw) throw new RangeError("the start's own");
  if (input?.none) return { count: 3 };
  // A memory of its own, as a job's own WebAssembly module has, watched beside the core's.
  const memory = input?.pages ? new WebAssembly.Memory({ initial: input.pages, maximum: 64 }) : null;
  if (memory) tools.watchMemory(memory);
  const order = [];
  let total = 0;
  return {
    add(n) {
      total += n;
      return total;
    },
    total: () => total,
    async slow({ tag, ms }) {
      order.push(`${tag}+`);
      await wait(ms);
      order.push(`${tag}-`);
      return tag;
    },
    order: () => order,
    throws() {
      throw new TypeError("the call's own");
    },
    unsendable: () => () => 1,
    echo: (args) => args,
    bytes: (n) => new Uint8Array(n).fill(7),
    length: (buffer) => [buffer.byteLength, new Uint8Array(buffer)[1]],
    grow: (pages) => memory.grow(pages),
    core: () => (tools.fastwsp === null ? null : tools.fastwsp.version),
    digest() {
      const { Block } = tools.fastwsp.ground.block;
      const block = tools.core(() => Block.fromI32([3], [1, 2, 3]));
      const digest = tools.core(() => block.digest());
      block.free();
      return digest;
    },
    send(messages) {
      for (const message of messages) tools.send(message);
      return messages.length;
    },
    spin() {
      tools.sample();
      for (;;) tools.core(() => 0);
    },
    exit(code) {
      process.exit(code);
    },
  };
}
