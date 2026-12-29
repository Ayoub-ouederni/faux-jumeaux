// The machine of the contract, in JavaScript. Works in a browser and in Node.

/** Same order as `Verdict` in crates/machine/src/lib.rs. */
export const VERDICTS = [
  'Same', 'DifferentOutput', 'RewriteCrashed', 'RewriteTooSlow', 'OriginalCrashed', 'OutOfScope',
  'OriginalOutOfMemory', 'RewriteOutOfMemory', 'OriginalTooLong',
];
/** Same order as `Stop` in crates/machine/src/lib.rs. */
export const STOPS = [
  'Exit', 'Paused', 'HeapFull', 'StackFull', 'OutOfScope', 'OutputFull', 'BadAccess', 'BadJump', 'BadInstruction',
];
const DIFFERENCES = new Set(['DifferentOutput', 'RewriteCrashed', 'RewriteTooSlow']);
const DOES_NOT_FIT = 255;

/** Steps both programs may use together in one transaction, as in crates/contract/src/lib.rs. */
export const STEPS_PER_TRANSACTION = 1_100_000;
export const MAX_INPUT = 60_000;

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
  rule(input, { maxSteps = 10_000_000, totalSteps = STEPS_PER_TRANSACTION } = {}) {
    this.#setInput(input);
    const verdict = this.#x.duel(input.length, maxSteps, totalSteps);
    return verdict === DOES_NOT_FIT ? 'NeedsTrial' : VERDICTS[verdict];
  }

  /** Same as `rule`, with everything there is to see. */
  duel(input, limits) {
    const verdict = this.rule(input, limits);
    const [original, rewrite] = [0, 1].map((side) => this.#answer(side));
    return { verdict, difference: isDifference(verdict), original, rewrite };
  }

  /** Same as `duel`, however many transactions it takes. `large` says if one is not enough. */
  judge(input) {
    const duel = this.duel(input);
    if (duel.verdict !== 'NeedsTrial') return { ...duel, large: false };
    return { ...this.duel(input, { totalSteps: 2 ** 31 }), large: true };
  }

  /** Runs only one of the two programs (0: the original, 1: the rewrite). */
  run(side, input, steps = STEPS_PER_TRANSACTION) {
    this.#setInput(input);
    const stop = STOPS[this.#x.run(side, input.length, steps)];
    return { stop, ...this.#answer(side) };
  }

  #answer(side) {
    return {
      steps: this.#x.steps(side),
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
