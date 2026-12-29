// Hunts away from the page, so that it stays smooth.
import { Hunter } from '../js/hunter.mjs';
import { Bench } from '../js/machine.mjs';
import * as makers from '../js/makers.mjs';

/** Starts with one message, and goes on until it finds something or is terminated. `make` is the name of a function
 *  of js/makers.mjs; without it, the inputs are damaged `examples`. */
self.onmessage = async ({ data: { wasm, original, rewrite, examples, make, seed } }) => {
  const bench = await Bench.create(wasm);
  bench.load(original, rewrite);
  const hunter = new Hunter(bench, make ? makers[make] : examples, seed);
  const started = performance.now();
  // A different answer is easier to understand than a slow one: tries for that first.
  const answers = (verdict) => verdict === 'DifferentOutput' || verdict === 'RewriteCrashed';
  for (;;) {
    const patient = performance.now() - started < 15_000;
    const until = performance.now() + 120;
    let find = null;
    while (!find && performance.now() < until) find = patient ? hunter.hunt(20, answers) : hunter.hunt(20);
    const { tries } = hunter;
    const seconds = (performance.now() - started) / 1000;
    self.postMessage({ find: find && hunter.shrink(find), tries, seconds });
    if (find) return;
  }
};
