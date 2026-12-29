// The automatic hunter: looks for an input on which two programs disagree, by running both on inputs made
// at random, thousands of times per second. The inputs are damaged examples, or what a function makes.
import { isDifference } from './machine.mjs';

/** Bytes that often mean something in a file format. */
const TELLING = [0, 1, 2, 3, 4, 7, 8, 9, 0x21, 0x2c, 0x3b, 0x7f, 0x80, 0xf9, 0xfe, 0xff];

/** An example, with some damage. */
export function damage(example, random) {
  const bytes = [...example];
  for (let edits = 1 + random(4); edits > 0; edits--) {
    // The beginning of a file decides about the rest: look there more often.
    const reach = random(3) === 0 ? Math.min(bytes.length, 64) : bytes.length;
    const at = random(reach || 1);
    const telling = TELLING[random(TELLING.length)];
    switch (random(6)) {
      case 0: bytes[at] = random(256); break;
      case 1: bytes[at] = telling; break;
      case 2: bytes[at] ^= 1 << random(8); break;
      case 3: bytes.length = Math.min(bytes.length, at + 1); break;
      case 4: bytes.splice(at, 0, telling); break;
      default: bytes.splice(at, 1);
    }
  }
  return Uint8Array.from(bytes);
}

export class Hunter {
  #bench;
  #make;
  #state;
  tries = 0;

  /**
   * @param {Bench} bench with the two programs loaded
   * @param {Uint8Array[] | ((random: (below: number) => number) => Uint8Array)} source inputs both programs
   *   understand, the more varied the better; or a function that makes them, such as those of js/makers.mjs
   * @param {number} seed the same seed always leads to the same finds
   */
  constructor(bench, source, seed = 1) {
    this.#bench = bench;
    if (typeof source === 'function') {
      this.#make = source;
    } else {
      const examples = source.length ? source : [new Uint8Array(1)];
      this.#make = (random) => damage(examples[random(examples.length)], random);
    }
    this.#state = seed >>> 0 || 1;
  }

  /** A whole number between 0 and `below`, excluded (xorshift). */
  #random = (below) => {
    let x = this.#state;
    x ^= x << 13;
    x ^= x >>> 17;
    x ^= x << 5;
    this.#state = x >>> 0;
    return this.#state % below;
  };

  /** The next input to try. */
  next() {
    return this.#make(this.#random);
  }

  /**
   * Tries `count` inputs. Returns the first that separates the programs, or null.
   * @param {(verdict: string) => boolean} wanted which verdicts count as a find
   */
  hunt(count, wanted = isDifference) {
    for (let i = 0; i < count; i++) {
      this.tries++;
      const input = this.next();
      if (wanted(this.#bench.rule(input))) return input;
    }
    return null;
  }

  /** Makes a find as short and as plain as possible, keeping its verdict. */
  shrink(input) {
    const verdict = this.#bench.rule(input);
    const still = (candidate) => this.#bench.rule(candidate) === verdict;
    let best = input;
    for (let size = best.length >> 1; size > 0; size >>= 1) {
      for (let at = best.length - size; at >= 0; at -= size) {
        const candidate = Uint8Array.from([...best.subarray(0, at), ...best.subarray(at + size)]);
        if (still(candidate)) best = candidate;
      }
    }
    return best;
  }
}
