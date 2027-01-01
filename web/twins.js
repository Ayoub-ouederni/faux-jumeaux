// The two gentlemen of the masthead. They are not identical either.
import { circle } from './ink.js';
import { el } from './dom.js';
import { portrait } from './portrait.js';

/** What differs on the right one, and where to circle it: left, right, top, bottom in fractions. */
const DIFFERENCES = {
  hatband: [0.26, 0.76, 0.24, 0.34],
  eyebrow: [0.56, 0.7, 0.34, 0.44],
  moustache: [0.22, 0.78, 0.56, 0.74],
  tie: [0.4, 0.6, 0.78, 0.98],
  mole: [0.31, 0.37, 0.51, 0.56],
};

export function twins(left, right, news) {
  left.innerHTML = portrait();
  right.innerHTML = portrait({ band: 'none', eyebrow: 'raised', moustache: 'drooping', neck: 'tie', cheek: 'mole' });
  const pencil = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  pencil.setAttribute('class', 'overlay');
  right.append(pencil);
  const found = [];
  const total = Object.keys(DIFFERENCES).length;
  Object.entries(DIFFERENCES).forEach(([name, [l, r, t, b]]) => {
    const spot = el('button', {
      type: 'button', class: 'spot', 'aria-label': `The ${name} differs`,
      style: `left:${l * 100}%;top:${t * 100}%;width:${(r - l) * 100}%;height:${(b - t) * 100}%`,
    });
    spot.addEventListener('click', () => {
      spot.remove();
      found.push({ left: l, right: r, top: t, bottom: b });
      circle(pencil, found, { animate: false });
      const last = pencil.lastElementChild;
      last.style.animation = 'draw 420ms ease-out both';
      news.textContent = found.length === total
        ? 'All five. You have the eye for this job.'
        : `${found.length} of ${total} found.`;
    });
    right.append(spot);
  });
}
