// A hunter who lies: turns two runs that agree into a long claim that says they do not. Used by the page, by
// tools/evidence.mjs and by the tests, to show that anybody can prove it false.
import { RECORD } from './machine.mjs';
import { fromHex, nameOf } from './stellar.mjs';

/** What the fingerprint of an ending starts with, and where the exit code is: see crates/machine/src/slice.rs. */
const ENDING = 5;
const EXIT_CODE = 4 * 9;

/**
 * @param runs what `Bench.longRuns` returns
 * @param {number} from the slice of the rewrite where the lie starts
 * @returns the same runs, but for the end of the rewrite, which is now said to answer something else
 */
export function lieAbout([original, rewrite], from) {
  const ending = rewrite.ending.slice();
  ending[EXIT_CODE] ^= 1;
  const records = rewrite.records.map((record, i) => (i < from ? record : crypto.getRandomValues(new Uint8Array(RECORD))));
  // The last fingerprint must match the ending, or the contract would refuse the claim at once.
  records[records.length - 1] = fromHex(nameOf(Uint8Array.of(ENDING, ...ending)));
  return [original, { ...rewrite, records, ending }];
}
