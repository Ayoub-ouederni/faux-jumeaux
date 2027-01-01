// The machine of the contract, in JavaScript. Works in a browser and in Node.

/** Same order as `Verdict` in crates/machine/src/lib.rs. */
export const VERDICTS = [
  'Same', 'DifferentOutput', 'RewriteCrashed', 'RewriteTooSlow', 'OriginalCrashed', 'OutOfScope',
  'OriginalOutOfMemory', 'RewriteOutOfMemory', 'OriginalTooLong', 'RewriteTooHungry',
];
/** Same order as `Stop` in crates/machine/src/lib.rs. */
export const STOPS = [
  'Exit', 'Paused', 'HeapFull', 'StackFull', 'OutOfScope', 'OutputFull', 'BadAccess', 'BadJump', 'BadInstruction',
];
const DIFFERENCES = new Set(['DifferentOutput', 'RewriteCrashed', 'RewriteTooSlow', 'RewriteTooHungry']);
const DOES_NOT_FIT = 255;

/** Steps both programs may use together in one transaction, as in crates/contract/src/lib.rs. */
export const STEPS_PER_TRANSACTION = 1_100_000;
export const MAX_INPUT = 60_000;
/** Largest `max_steps` of a pact, as in crates/contract/src/lib.rs. */
export const MAX_STEP_LIMIT = 1_000_000_000;
/** Bytes in a page of memory. */
export const PAGE = 1_024;
/** The machine counts steps in 32 bits. */
const NO_LIMIT = 2 ** 32 - 1;
/**
 * What a trial can take. One transaction reads at most 400 entries, and each page of memory is one. Many more
 * steps would fit, but not the patience of whoever signs a transaction for each million.
 */
const [TRIAL_PAGES, TRIAL_STEPS] = [350, 40_000_000];
/** Length of a fingerprint, in bytes. */
export const RECORD = 32;

export class Bench {
  #x;

  /** @param {BufferSource | WebAssembly.Module} wasm the contents of js/machine.wasm */
  static async create(wasm) {
    const result = await WebAssembly.instantiate(wasm, {});
    const bench = new Bench();
    bench.#x = (result.instance ?? result).exports;
    return bench;
  }

  #bytes(address, length) {
    return new Uint8Array(this.#x.memory.buffer, address, length);
  }

  /** Loads the two `.fj` files to compare. */
  load(original, rewrite) {
    [original, rewrite].forEach((file, side) => {
      this.#bytes(this.#x.program_buffer(side), file.length).set(file);
      if (!this.#x.load(side, file.length)) throw new Error('not a valid .fj program');
    });
  }

  #setInput(input) {
    if (input.length > MAX_INPUT) throw new Error(`an input is at most ${MAX_INPUT} bytes`);
    this.#bytes(this.#x.input_buffer(), input.length).set(input);
  }

  /**
   * Says what the contract would rule on `input`. Fast: nothing is copied out.
   * @returns {string} one of VERDICTS, or 'NeedsTrial' if `totalSteps` is not enough to decide
   */
  rule(input, { maxSteps = 10_000_000, totalSteps = STEPS_PER_TRANSACTION, memoryFactor = 0 } = {}) {
    this.#setInput(input);
    const verdict = this.#x.duel(input.length, maxSteps, totalSteps, memoryFactor);
    return verdict === DOES_NOT_FIT ? 'NeedsTrial' : VERDICTS[verdict];
  }

  /** Same as `rule`, with everything there is to see. */
  duel(input, limits) {
    const verdict = this.rule(input, limits);
    const [original, rewrite] = [0, 1].map((side) => this.#answer(side));
    return { verdict, difference: isDifference(verdict), original, rewrite };
  }

  /**
   * Same as `duel`, however many steps it takes. `large` says if one transaction is not enough, and `long` if
   * a trial over several is not either: that leaves long claims.
   */
  judge(input, limits) {
    const duel = this.duel(input, limits);
    if (duel.verdict !== 'NeedsTrial') return { ...duel, large: false, long: false };
    const whole = this.duel(input, { ...limits, totalSteps: NO_LIMIT });
    const { original, rewrite } = whole;
    const pages = Math.max(original.pages, rewrite.pages) + original.output.length / PAGE;
    return { ...whole, large: true, long: pages > TRIAL_PAGES || original.steps + rewrite.steps > TRIAL_STEPS };
  }

  /** How many instructions of both programs have run at least once since they were loaded. */
  reached() {
    return this.#x.reached();
  }

  /** Runs only one of the two programs (0: the original, 1: the rewrite). */
  run(side, input, steps = STEPS_PER_TRANSACTION) {
    this.#setInput(input);
    const stop = STOPS[this.#x.run(side, input.length, steps)];
    return { stop, ...this.#answer(side) };
  }

  /**
   * Follows one of the two programs slice by slice, with the fingerprints a long claim lists: see
   * crates/machine/src/slice.rs. A bench follows one run at a time.
   */
  trace(side, input) {
    const x = this.#x;
    this.#setInput(input);
    x.trace_begin(side);
    let stop = 'Paused';
    return {
      /** Runs the next slice and returns its fingerprint. After the end, always the same one. */
      next: () => {
        this.#setInput(input);
        stop = STOPS[x.trace_slice(input.length)];
        return this.#bytes(x.trace_buffer(), RECORD).slice();
      },
      /** Runs the next slice and returns what the contract needs to replay it. */
      prove: () => {
        this.#setInput(input);
        const length = x.trace_prove(input.length);
        return this.#bytes(x.trace_buffer(), length).slice();
      },
      get stop() { return stop; },
      get steps() { return x.trace_steps() >>> 0; },
      /** How the run ends, as `long_answer` wants it. */
      ending: () => {
        const length = x.trace_ending();
        return this.#bytes(x.trace_buffer(), length).slice();
      },
    };
  }

  /**
   * Both runs, as a long claim shows them: a list of fingerprints and an ending for each.
   * @param {(progress: { side: number, steps: number }) => void} onSlice
   */
  longRuns(input, { maxSteps = MAX_STEP_LIMIT, onSlice = () => {} } = {}) {
    let limit = maxSteps;
    return [0, 1].map((side) => {
      const run = this.trace(side, input);
      const records = [];
      do {
        records.push(run.next());
        onSlice({ side, steps: run.steps });
      } while (run.stop === 'Paused' && run.steps <= limit);
      limit = this.#x.trace_limit(run.steps) >>> 0;
      return { records, ending: run.ending(), stop: run.stop, steps: run.steps };
    });
  }

  /**
   * Checks the list of a long claim against the real runs. Returns the first false slice and the proof that
   * contests it, or null if every fingerprint is true.
   * @param {[Uint8Array[], Uint8Array[]]} lists what the hunter says about each run
   */
  findLie(input, lists, onSlice = () => {}) {
    for (const side of [0, 1]) {
      const run = this.trace(side, input);
      const wrong = lists[side].findIndex((record) => {
        const real = run.next();
        onSlice({ side, steps: run.steps, record: real });
        return real.some((byte, i) => byte !== record[i]);
      });
      if (wrong < 0) continue;
      const again = this.trace(side, input);
      for (let i = 0; i < wrong; i++) again.next();
      return { slice: wrong + side * lists[0].length, proof: again.prove() };
    }
    return null;
  }

  #answer(side) {
    return {
      steps: this.#x.steps(side) >>> 0,
      pages: this.#x.pages(side),
      exitCode: this.#x.exit_code(side),
      output: this.#bytes(this.#x.output(side), this.#x.output_len(side)).slice(),
    };
  }
}

export const isDifference = (verdict) => DIFFERENCES.has(verdict);

/** Position of the first byte that differs, or -1. */
export function firstDifference(a, b) {
  const shorter = Math.min(a.length, b.length);
  for (let i = 0; i < shorter; i++) if (a[i] !== b[i]) return i;
  return a.length === b.length ? -1 : shorter;
}
