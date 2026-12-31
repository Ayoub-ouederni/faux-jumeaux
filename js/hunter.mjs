// The automatic hunter: looks for an input on which two programs disagree, by running both on inputs made
// at random, thousands of times per second. The inputs are damaged examples, or what a function makes. Those that
// make a program run code it had never run before are kept, and damaged in turn: that is how it finds its way into
// programs it knows nothing about. The big fuzzers do the same, with much more besides.
import { readImage } from './image.mjs';
import { MAX_INPUT, isDifference } from './machine.mjs';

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

/** Inputs of many kinds: numbers, text, data. */
const ANYTHING = [
  '', '0', '-1.5e3', 'a b', '{"a":[1,true,"x"]}', '<a b="c">d</a>', 'a=1&b=2', 'x,y\n1,2\n', 'GET / HTTP/1.1\r\nHost: a\r\n\r\n',
  '\0\0\0\0', '\x01\0\0\0\x02\0\0\0',
];

/**
 * Examples for programs nobody has told us anything about: a bit of everything, and the words that are inside
 * them. A program that reads GIF files contains the word GIF somewhere.
 * @param {Uint8Array[]} programs their `.fj` files
 */
export function guesses(programs) {
  const words = programs.flatMap((file) => {
    const { dataLength } = readImage(file);
    const data = String.fromCharCode.apply(null, file.subarray(file.length - dataLength));
    return data.match(/[\x20-\x7e]{3,40}/g) ?? [];
  });
  return [...new Set([...ANYTHING, ...words])].map((text) => Uint8Array.from(text, (letter) => letter.charCodeAt(0)));
}

/** The beginning of one input, and the end of another. */
function graft(one, other, random) {
  const [head, tail] = [one.subarray(0, random(one.length + 1)), other.subarray(random(other.length + 1))];
  const whole = new Uint8Array(head.length + tail.length);
  whole.set(head);
  whole.set(tail, head.length);
  return whole;
}

export class Hunter {
  #bench;
  #make;
  #state;
  #learns;
  /** Inputs that reached new code, in the order they were found, and the instructions reached so far. */
  #kept = [];
  #reached = 0;
  tries = 0;
  /** How many of them both programs answered, with the same answer. The others say nothing about the two. */
  compared = 0;

  /**
   * @param {Bench} bench with the two programs loaded
   * @param {Uint8Array[] | ((random: (below: number) => number) => Uint8Array)} source inputs both programs
   *   understand, the more varied the better; or a function that makes them, such as those of js/makers.mjs
   * @param {number} seed the same seed always leads to the same finds, on a bench just loaded
   * @param {{ learns?: boolean }} options `learns`: false to damage nothing but the examples
   */
  constructor(bench, source, seed = 1, { learns = true } = {}) {
    this.#bench = bench;
    this.#learns = learns;
    if (typeof source === 'function') {
      this.#make = source;
    } else {
      const examples = source.length ? source : [new Uint8Array(1)];
      this.#make = (random) => damage(examples[random(examples.length)], random);
    }
    this.#state = seed >>> 0 || 1;
  }

  /** The inputs that taught it something: good examples for another hunter. */
  get learned() {
    return [...this.#kept];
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
    const [random, kept] = [this.#random, this.#kept];
    let input;
    if (!kept.length || random(2) === 0) {
      input = this.#make(random);
    } else {
      // The last ones went the furthest.
      const one = kept[random(2) ? random(kept.length) : kept.length - 1 - random(Math.min(kept.length, 8))];
      input = random(4) ? damage(one, random) : graft(one, kept[random(kept.length)], random);
    }
    return input.subarray(0, MAX_INPUT);
  }

  /** Runs both programs on an input, and keeps it if it reached something new. */
  #rule(input) {
    const verdict = this.#bench.rule(input);
    if (verdict === 'Same') this.compared++;
    if (this.#learns) {
      const reached = this.#bench.reached();
      if (reached > this.#reached) this.#kept.push(input);
      this.#reached = reached;
    }
    return verdict;
  }

  /**
   * Tries `count` inputs. Returns the first that separates the programs, or null.
   * @param {(verdict: string) => boolean} wanted which verdicts count as a find
   */
  hunt(count, wanted = isDifference) {
    for (let i = 0; i < count; i++) {
      this.tries++;
      const input = this.next();
      if (wanted(this.#rule(input))) return input;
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
