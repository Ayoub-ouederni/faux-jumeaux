// Runs the film away from the page: a billion steps take a few seconds. One message, one answer, some news in between.
import { Bench, MAX_STEP_LIMIT, RECORD } from '../js/machine.mjs';

/** Fingerprints per piece of news. */
const BATCH = 24;

const TASKS = {
  /** What the contract would rule. */
  judge: (bench, input) => bench.judge(input, { maxSteps: MAX_STEP_LIMIT }),
  /** Both runs, as a long claim shows them. */
  runs: (bench, input) => bench.longRuns(input),
  /** Checks the lists of a long claim, and says each real fingerprint as it goes. */
  check(bench, input, lists) {
    let batch = [];
    const say = () => {
      const news = new Uint8Array(batch.length * RECORD);
      batch.forEach((record, i) => news.set(record, i * RECORD));
      self.postMessage({ news });
      batch = [];
    };
    const lie = bench.findLie(input, lists, ({ record }) => {
      batch.push(record);
      if (batch.length === BATCH) say();
    });
    if (batch.length) say();
    return lie;
  },
};

self.onmessage = async ({ data: { task, wasm, original, rewrite, input, lists } }) => {
  const bench = await Bench.create(wasm);
  bench.load(original, rewrite);
  self.postMessage({ result: TASKS[task](bench, input, lists) });
};
