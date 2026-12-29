// Hunts away from the page, so that it stays smooth.
import { Hunter } from '../js/hunter.mjs';
import { Bench } from '../js/machine.mjs';

let round = 0;

self.onmessage = async ({ data }) => {
  const mine = ++round;
  if (data.stop) return;
  const { wasm, original, rewrite, examples, seed } = data;
  const bench = await Bench.create(wasm);
  bench.load(original, rewrite);
  const hunter = new Hunter(bench, examples, seed);
  const started = performance.now();
  // A different answer is easier to understand than a slow one: tries for that first.
  const answers = (verdict) => verdict === 'DifferentOutput' || verdict === 'RewriteCrashed';
  while (mine === round) {
    const patient = performance.now() - started < 15_000;
    const until = performance.now() + 120;
    let find = null;
    while (!find && performance.now() < until) find = patient ? hunter.hunt(20, answers) : hunter.hunt(20);
    const { tries } = hunter;
    const seconds = (performance.now() - started) / 1000;
    if (find) {
      self.postMessage({ find: hunter.shrink(find), tries, seconds });
      return;
    }
    self.postMessage({ tries, seconds });
    // Lets a "stop" message in.
    await new Promise((resolve) => setTimeout(resolve));
  }
};
