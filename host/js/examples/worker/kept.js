// The example's started module: startWorker runs its default export once, in a Worker that stays, and the page calls
// the functions it gives. It holds a fold of table D5 from call to call. D5's points are stored once as two blocks in
// the browser's private file system, and every batch reads them back by digest, checked.
export default async function start(input, tools) {
  const { fastwsp, core } = tools;
  const { Block } = fastwsp.ground.block;
  const { ObservedFold } = fastwsp.make.data;
  const store = await tools.openStore("host-example");
  const table = core(() => fastwsp.make.data.fromRule("D5", 20261204));
  const points = table.points;
  const xs = core(() => Block.fromRationals([points.length, table.domain.length], points.flatMap(([x]) => x)));
  const ys = core(() => Block.fromI32([points.length], points.map(([, y]) => y)));
  const blocks = [await store.put(xs), await store.put(ys)];
  xs.free();
  ys.free();
  const fold = new ObservedFold(table.domain, table.classes);
  let batches = 0;
  return {
    async add(n) {
      for (let b = 0; b < n; b++) {
        const x = await store.get(blocks[0], Block);
        const y = await store.get(blocks[1], Block);
        core(() => fold.addBlock(x, y, "aim"));
        x.free();
        y.free();
        tools.sample();
      }
      batches += n;
      return { batches, seen: fold.seen };
    },
    async keep() {
      const digest = await store.put(fold);
      const back = await store.get(digest, ObservedFold);
      const same = core(() => back.digest()) === digest;
      back.free();
      return { batches, digest, same };
    },
    spin() {
      for (;;) core(() => 0); // never ends: only aborting the call, which ends the Worker, stops it
    },
  };
}
