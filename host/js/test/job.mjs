// The job worker.test.mjs runs: one module, its case named by the input.
import { MemoryDirectory } from "./directory.mjs";

const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

export default async function job(input, tools) {
  const { fastwsp, core } = tools;
  const { Block } = fastwsp.ground.block;
  const classes = () => {
    const table = core(() => fastwsp.make.data.fromRule("D5", 20261204));
    return table.points.map(([, y]) => y);
  };
  switch (input.case) {
    case "block": {
      const block = core(() => Block.fromI32([512], classes()));
      const bytes = core(() => block.bytes());
      const digest = core(() => block.digest());
      block.free();
      return input.bytes ? bytes : { digest, length: bytes.length };
    }
    case "grow": {
      const block = core(() => Block.fromI32([input.n], new Array(input.n).fill(7)));
      const digest = core(() => block.digest());
      block.free();
      return digest;
    }
    case "nothing":
      return null;
    case "samples":
      for (let i = 0; i < input.n; i++) {
        tools.sample();
        await wait(2);
      }
      return input.n;
    case "send":
      for (const message of input.messages) tools.send(message);
      return input.messages.length;
    case "input":
      return [input.buffer.byteLength, new Uint8Array(input.buffer)[3]];
    case "nested":
      return core(() => core(() => 1) + core(() => 2));
    case "throw-core":
      return core(() => Block.read(new Uint8Array([1, 2, 3])));
    case "throw":
      throw new RangeError("the job's own");
    case "spin":
      tools.sample();
      for (;;) core(() => 0);
    case "store": {
      const store = await tools.openStore("jobs", { directory: new MemoryDirectory() });
      const block = core(() => Block.fromI32([512], classes()));
      const digest = await store.put(block);
      const back = await store.get(digest, Block);
      const same = core(() => back.digest()) === digest;
      block.free();
      back.free();
      return { digest, same, listed: await store.list() };
    }
    default:
      throw new TypeError(`no case ${input.case}`);
  }
}
