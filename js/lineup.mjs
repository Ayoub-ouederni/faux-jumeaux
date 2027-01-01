// The line-up: ten rewrites of cJSON that somebody has told apart from it, and two rewrites nobody has.
// Used by the page, by tools/evidence.mjs and by the tests.

const THESIS = 'https://github.com/margra2/cjson-rust-porting';

/** In the order of the thesis they come from. `text` separates each one from the original. */
export const SUSPECTS = [
  { program: 'json-manual', name: 'By hand', note: 'thesis author', text: '1e' },
  { program: 'json-claude', name: 'Claude Opus 4.6', text: '6710828571428571' },
  { program: 'json-codex', name: 'GPT-5.4', text: '"\\u12\\""' },
  { program: 'json-gemini', name: 'Gemini 3 Pro Preview', text: '1e400' },
  { program: 'json-qwen', name: 'Qwen3.5-27B', text: '{"b":1,"a":2,"b":3}' },
  { program: 'json-kimi1', name: 'Kimi K2.7-Code', note: 'first try', text: '"中"' },
  { program: 'json-kimi2', name: 'Kimi K2.7-Code', note: 'second try', text: 'nulé' },
  { program: 'json-kimi3', name: 'Kimi K2.7-Code', note: 'third try', text: '+1' },
  { program: 'json-kimi4', name: 'Kimi K2.7-Code', note: 'fourth try', text: '"é"' },
  { program: 'json-kimi5', name: 'Kimi K2.7-Code', note: 'fifth try', text: '01' },
].map((suspect) => ({ ...suspect, original: 'json-original', source: THESIS, full: [suspect.name, suspect.note].filter(Boolean).join(', ') }));

/** `make` is the function of js/makers.mjs that makes inputs for them. */
export const REAL_TWINS = [
  {
    original: 'tokens-original', program: 'tokens-port', name: 'jsmn', rewrite: 'jsmn-rs', does: 'cuts JSON into tokens',
    make: 'jsonBytes', text: '{"a":[1,true,"x"]}', source: 'https://github.com/Benjmhart/jsmn-rs',
  },
  {
    original: 'http-original', program: 'http-port', name: 'picohttpparser', rewrite: 'picohttpparser-rs', does: 'reads HTTP messages',
    make: 'httpText', text: 'GET / HTTP/1.1\r\nHost: x.y\r\n\r\n', source: 'https://github.com/Benjmhart/picohttpparser-rs',
  },
];

/** Every program of the line-up, by file name in programs/built/. */
export const LINEUP = [...new Set([...SUSPECTS, ...REAL_TWINS].flatMap(({ original, program }) => [original, program]))];

/** What an answer of programs/adapters/json.c means: a text for a person. */
export function readAnswer({ output }, stopped = '') {
  if (stopped) return stopped;
  const text = new TextDecoder().decode(output);
  if (text === 'refused') return 'refuses';
  // Numbers come as the 64 bits of a `double`, after a "#". Texts between quotes are left alone.
  return text.slice(1).replace(/"(?:[^"\\]|\\.)*"|#([0-9a-f]{16})/g, (all, bits) => {
    if (!bits) return all;
    const view = new DataView(new ArrayBuffer(8));
    view.setBigUint64(0, BigInt(`0x${bits}`));
    return String(view.getFloat64(0));
  });
}
