// The example's job, run in a Worker of its own by runInWorker. Table D5's 512 points are stored as two blocks, the
// inputs and the classes, in the browser's private file system; a fold is fed from them `batches` times, each time
// read back from the store and checked against its digest; then the fold itself is stored and read back.
export default async function job(input, tools) {
  const { fastwsp, core } = tools;
  const { Block } = fastwsp.ground.block;
  const { ObservedFold } = fastwsp.make.data;
  if (input.spin) {
    for (;;) core(() => 0); // never ends: only the page's abort stops it
  }
  const store = await tools.openStore("host-example");
  const table = core(() => fastwsp.make.data.fromRule("D5", 20261204));
  const points = table.points;
  const xs = core(() => Block.fromRationals([points.length, table.domain.length], points.flatMap(([x]) => x)));
  const ys = core(() => Block.fromI32([points.length], points.map(([, y]) => y)));
  const blocks = [await store.put(xs), await store.put(ys)];
  xs.free();
  ys.free();
  const fold = new ObservedFold(table.domain, table.classes);
  for (let b = 1; b <= input.batches; b++) {
    const x = await store.get(blocks[0], Block);
    const y = await store.get(blocks[1], Block);
    core(() => fold.addBlock(x, y, "aim"));
    x.free();
    y.free();
    if (b % 100 === 0) tools.send({ batch: b });
    tools.sample();
  }
  const kept = await store.put(fold);
  const back = await store.get(kept, ObservedFold);
  const same = core(() => back.digest()) === kept;
  back.free();
  fold.free();
  return { blocks, fold: kept, same, listed: await store.list(), persisted: await store.persisted() };
}
