// Everything drawn by hand: printed cells, red pencil, stamps.
import { calm } from './dom.js';

const SVG = 'http://www.w3.org/2000/svg';
const INK = '#1b1a1c';
const SPOT = '#ffc40c';

/** A number between -1 and 1 that is always the same for the same place: print does not flicker. */
function wobble(a, b) {
  const x = Math.sin(a * 127.1 + b * 311.7) * 43758.5453;
  return (x - Math.floor(x)) * 2 - 1;
}

/** Prints a canvas of giflib (0: paper, 1: foreground, 2: background) on graph paper. */
export function printCells(canvas, pixels, width, height) {
  const scale = window.devicePixelRatio || 1;
  const cell = canvas.clientWidth / width;
  canvas.width = Math.round(canvas.clientWidth * scale);
  canvas.height = Math.round(cell * height * scale);
  const pen = canvas.getContext('2d');
  pen.scale(scale, scale);
  pen.clearRect(0, 0, canvas.width, canvas.height);

  pen.fillStyle = 'rgba(27, 26, 28, 0.16)';
  const dot = Math.max(1, cell * 0.09);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) pen.fillRect((x + 0.5) * cell - dot / 2, (y + 0.5) * cell - dot / 2, dot, dot);
  }
  // The second colour never lands exactly where it should.
  const shift = cell * 0.14;
  pen.fillStyle = SPOT;
  pixels.forEach((value, i) => {
    if (value === 2) pen.fillRect((i % width) * cell + shift, Math.floor(i / width) * cell + shift, cell + 0.4, cell + 0.4);
  });
  pen.fillStyle = INK;
  pixels.forEach((value, i) => {
    if (value !== 1) return;
    const [x, y] = [i % width, Math.floor(i / width)];
    const [dx, dy] = [wobble(x, y) * cell * 0.05, wobble(y, x) * cell * 0.05];
    pen.fillRect(x * cell + dx + 0.4, y * cell + dy + 0.4, cell - 0.4 + dx, cell - 0.4 + dy);
  });
}

/** Groups the pixels that differ into at most `most` boxes, in cells. */
export function differences(a, b, width, most = 4) {
  const cells = [];
  for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) cells.push([i % width, Math.floor(i / width)]);
  let boxes = [];
  for (const [x, y] of cells) {
    const near = (box) => x >= box.left - 3 && x <= box.right + 3 && y >= box.top - 3 && y <= box.bottom + 3;
    const touched = boxes.filter(near);
    const merged = touched.reduce(merge, { left: x, right: x, top: y, bottom: y });
    boxes = [...boxes.filter((box) => !touched.includes(box)), merged];
  }
  while (boxes.length > most) boxes = [merge(boxes[0], boxes[1]), ...boxes.slice(2)];
  return { count: cells.length, boxes };
}

const merge = (a, b) => ({
  left: Math.min(a.left, b.left), right: Math.max(a.right, b.right),
  top: Math.min(a.top, b.top), bottom: Math.max(a.bottom, b.bottom),
});

/** A loop drawn by a hand in a hurry: it goes a little further than one turn. */
function loop(cx, cy, rx, ry, seed) {
  const points = [];
  const start = -2.2 + wobble(seed, 1) * 0.3;
  for (let i = 0; i <= 26; i++) {
    const angle = start + (i / 26) * Math.PI * 2.24;
    const drift = 1 + (i / 26) * 0.07 + wobble(seed, i) * 0.02;
    points.push([cx + Math.cos(angle) * rx * drift, cy + Math.sin(angle) * ry * drift]);
  }
  let path = `M${points[0].map((n) => n.toFixed(1))}`;
  for (let i = 1; i < points.length - 1; i++) {
    const [x, y] = points[i];
    path += `Q${x.toFixed(1)},${y.toFixed(1)} ${((x + points[i + 1][0]) / 2).toFixed(1)},${((y + points[i + 1][1]) / 2).toFixed(1)}`;
  }
  return path;
}

/** Circles boxes with a red pencil on an SVG laid over a drawing. Boxes are in fractions of it. */
export function circle(svg, boxes, { animate = true } = {}) {
  const { clientWidth: width, clientHeight: height } = svg;
  svg.setAttribute('viewBox', `0 0 ${width} ${height}`);
  svg.replaceChildren(...boxes.map(({ left, right, top, bottom }, i) => {
    const path = document.createElementNS(SVG, 'path');
    const [cx, cy] = [((left + right) / 2) * width, ((top + bottom) / 2) * height];
    const rx = ((right - left) / 2) * width * 1.22 + 13;
    const ry = ((bottom - top) / 2) * height * 1.22 + 13;
    path.setAttribute('d', loop(cx, cy, rx, ry, i + 1));
    path.setAttribute('class', 'pencil');
    path.setAttribute('pathLength', '1');
    if (animate && !calm()) path.style.animation = `draw 420ms ${i * 160}ms ease-out both`;
    return path;
  }));
}
