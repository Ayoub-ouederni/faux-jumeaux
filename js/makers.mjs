// Make inputs for the hunter, for the programs of the line-up: small, varied, and wrong now and then. Each function
// takes `random`, which gives a whole number between 0 and its argument, excluded.
import { damage } from './hunter.mjs';

const NUMBERS = [
  '0', '-0', '1e5', '1E5', '1e+5', '0.1', '1.0', '01', '-01', '1.', '.5', '+1', '1e', '-', '--1', '-1.e2', '1e400', '1e-400',
  '2147483647', '2147483648', '-2147483649', '123456789012345678', '100000000000000000000', '1e15', '1e21', '5e-324', '1e308',
];
const LETTERS = [
  'a', 'b', 'Z', ' ', '/', 'é', 'ñ', '中', '😀', '\t', '\u007f', '\u0001',
  '\\n', '\\t', '\\"', '\\\\', '\\/', '\\b', '\\f', '\\r', '\\u00e9', '\\u001f', '\\ud83d\\ude00', '\\ud83d', '\\ude00', '\\x', '\\u12',
];
const WORDS = ['true', 'false', 'null', 'True', 'nul', 'nulé'];
const SPACES = [' ', '\n', '\t', '  ', '\r', '\f', '\u00a0'];
const MARKS = [',', ':', '"', '[', ']', '{', '}', 'x', '-', '.', 'e', '\\'];

const bytes = (text) => new TextEncoder().encode(text);

/** A JSON text. Always valid UTF-8. */
export function jsonText(random) {
  const pick = (list) => list[random(list.length)];
  const many = (most, make) => Array.from({ length: random(most) }, make);
  const space = () => (random(6) ? '' : pick(SPACES));
  const string = () => `"${many(6, () => pick(LETTERS)).join('')}"`;
  const number = () => {
    switch (random(6)) {
      case 0: return String(random(10));
      case 1: return String(random(2e9) - 1e9);
      case 2: return String(random(1e6) / pick([10, 100, 1000, 7, 3]));
      case 3: return `${random(100)}e${random(60) - 30}`;
      case 4: return `-${random(1000)}.${random(100_000)}`;
      default: return pick(NUMBERS);
    }
  };
  const list = (make) => many(4, make).join(',') + (random(30) ? '' : ',');
  const value = (depth) => {
    const kind = random(depth > 3 ? 4 : 7);
    const text = kind < 2 ? number() : kind === 2 ? string() : kind === 3 ? pick(WORDS)
      : kind < 5 ? `[${list(() => value(depth + 1))}${space()}]`
        : `{${list(() => `${space()}${random(4) ? pick(['"a"', '"b"', '"A"', '""']) : string()}${space()}:${value(depth + 1)}`)}}`;
    return space() + text + space();
  };

  let text = [...value(0)];
  if (random(5) === 0) {
    const at = random(text.length || 1);
    if (random(2)) text.splice(at, 1);
    else text.splice(at, 0, pick(MARKS));
  }
  if (random(12) === 0) text = [...text, pick([' x', '}', ' 1', ','])];
  return bytes(text.join(''));
}

/** A JSON text for a tokenizer, which accepts any bytes. */
export const jsonBytes = (random) => (random(2) ? jsonText(random) : damage(jsonText(random), random));

const HTTP_MARKS = ['\r', '\n', '\r\n', ' ', ':', '\0', '\t', '\u007f', '1', 'HTTP/1.1', '\r\n\r\n', '0\r\n', ';'];

/** A request, a response, headers alone or a body in chunks. */
export function httpText(random) {
  /** One of the first list, or now and then one of the second. */
  const pick = (good, odd = good) => {
    const list = random(12) ? good : odd;
    return list[random(list.length)];
  };
  const end = () => pick(['\r\n'], ['\n', '\r', '\r\n ', '']);
  const header = () => {
    const name = pick(['Host', 'A', 'Cookie', 'X-Long-Header-Name', 'transfer-encoding'], ['', 'B d', 'é', ' ']);
    const value = pick(['x.y', 'value value value', 'chunked', ' b ', '\tc', '"q:"', 'é'], ['', '\u007f', 'a\0b', 'a\u0001']);
    return `${name}${pick([':', ': '], [' :', ''])}${value}${end()}${random(9) ? '' : ` folded${end()}`}`;
  };
  // More than 32 is too many for programs/adapters/http.h.
  const headers = () => Array.from({ length: random(30) ? random(5) : 30 + random(5) }, header).join('');
  const version = () => `HTTP/${pick(['1.1', '1.0'], ['1.', '2.0', '1.12', ''])}`;
  const chunk = () => {
    const length = random(20);
    const size = (random(20) ? length : random(2 ** 31)).toString(16);
    return `${size}${pick([''], [';a=b', ' ', 'g'])}${end()}${'x'.repeat(length)}${end()}`;
  };
  let text = [
    () => `${pick(['GET', 'POST'], ['', 'A B', 'gét'])} ${pick(['/', '/a?b=c', '*', '/é'], ['', '/a b'])} ${version()}${end()}${headers()}${end()}`,
    () => `${version()} ${pick(['200', '404'], ['99', '1000', '20x', ''])}${pick([' OK', ' Not Found', '', ' '], ['x', '  \u00e9'])}${end()}${headers()}${end()}`,
    () => headers() + end(),
    () => `${Array.from({ length: random(4) }, chunk).join('')}0${end()}${random(2) ? headers() : ''}${end()}${pick(['', 'rest'])}`,
  ][random(4)]();
  for (let edits = random(2) * random(4); edits > 0; edits--) {
    const at = random(text.length + 1);
    text = random(2) ? text.slice(0, at) + pick(HTTP_MARKS) + text.slice(at) : text.slice(0, at) + text.slice(at + 1 + random(3));
  }
  return random(8) ? bytes(text) : damage(bytes(text), random);
}
