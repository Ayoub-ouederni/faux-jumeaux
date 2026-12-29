// Reads what programs/adapters/gif.c wrote: everything DGifSlurp says about a file.

const ERRORS = {
  101: 'could not open', 102: 'the file ends too early', 103: 'not a GIF file', 104: 'no screen description',
  105: 'no picture description', 106: 'no colours', 107: 'unknown record', 108: 'too many pixels',
  109: 'not enough memory', 110: 'already closed', 111: 'not readable', 112: 'the picture data is damaged',
  113: 'the end came too soon',
};

/** @returns {{ facts: [string, string][], picture: ImageData | null }} */
export function readOut({ output, steps }) {
  const view = new DataView(output.buffer, output.byteOffset, output.byteLength);
  let at = 0;
  const number = () => { const value = view.getInt32(at, true); at += 4; return value; };
  const bytes = (length) => { at += length; return output.subarray(at - length, at); };
  const palette = () => {
    const size = number();
    if (size < 0) return null;
    number();
    const colours = bytes(size * 3);
    return { size, colours };
  };
  const work = ['Work done', `${steps.toLocaleString('en-US')} steps`];
  if (output.length < 8) {
    const error = output.length >= 4 ? number() : 0;
    return { facts: [['Opening', `refused: ${ERRORS[error] ?? `error ${error}`}`], work], picture: null };
  }

  const version = [...bytes(6)].map((byte) => (byte >= 32 && byte < 127 ? String.fromCharCode(byte) : `\\x${byte.toString(16).padStart(2, '0')}`)).join('');
  const ok = number() === 1;
  const error = number();
  const [width, height] = [number(), number()];
  number(); // colour resolution
  number(); // aspect
  const screenColours = palette();
  const count = number();
  let picture = null;
  let place = 'none';
  let blocks = 0;
  for (let i = 0; i < count; i++) {
    const [left, top, w, h, interlaced] = [number(), number(), number(), number(), number()];
    const own = palette();
    const extensions = number();
    let transparent = -1;
    for (let j = 0; j < extensions; j++) {
      const kind = number();
      const data = bytes(number());
      if (kind === 0xf9 && data.length >= 4 && data[0] & 1) transparent = data[3];
      blocks++;
    }
    const pixels = bytes(w * h);
    if (i > 0) continue;
    place = `${w} × ${h}${interlaced ? ', interlaced' : ''}${left || top ? `, at ${left}, ${top}` : ''}`;
    picture = paint(pixels, w, h, own ?? screenColours, transparent);
  }
  return {
    facts: [
      ['Version', version],
      ['Outcome', ok ? 'read to the end' : `stopped: ${ERRORS[error] ?? `error ${error}`}`],
      ['Screen', `${width} × ${height}`],
      ['Colours', screenColours ? String(screenColours.size) : 'none'],
      ['Pictures', String(count)],
      ['First picture', place],
      ['Extra blocks', String(blocks)],
      work,
    ],
    picture,
  };
}

function paint(pixels, width, height, palette, transparent) {
  if (!width || !height) return null;
  const image = new ImageData(width, height);
  pixels.forEach((value, i) => {
    if (value === transparent) return;
    const colour = palette?.colours.subarray(value * 3, value * 3 + 3) ?? [value, value, value];
    // A pixel may use a colour the palette does not have.
    const known = colour.length === 3 ? colour : [255, 0, 255];
    image.data.set([...known, 255], i * 4);
  });
  return image;
}
