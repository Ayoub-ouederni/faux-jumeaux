// The two gentlemen of the masthead. They are not identical either.
import { circle } from './ink.js';
import { el } from './dom.js';

const PARTS = {
  // [left, right, where to circle on the right one: left, right, top, bottom in fractions]
  hatband: ['<path d="M31 40Q60 32 89 40L90 48Q60 40 30 48Z" fill="#ffc40c"/>', '', [0.26, 0.76, 0.24, 0.34]],
  eyebrow: ['<path d="M68 61Q75 57 82 61" class="line"/>', '<path d="M68 57Q76 50 83 58" class="line"/>', [0.56, 0.7, 0.34, 0.44]],
  moustache: [
    '<path d="M60 88Q49 81 38 88Q31 92 27 84Q28 100 45 97Q56 95 60 91Q64 95 75 97Q92 100 93 84Q89 92 82 88Q71 81 60 88Z"/>',
    '<path d="M60 86Q48 83 38 92Q31 99 27 106Q42 106 50 100Q57 95 60 92Q63 95 70 100Q78 106 93 106Q89 99 82 92Q72 83 60 86Z"/>',
    [0.22, 0.78, 0.56, 0.74],
  ],
  tie: [
    '<path d="M60 124L46 116L46 133ZM60 124L74 116L74 133Z" fill="#ffc40c" stroke="#1b1a1c" stroke-width="2"/><circle cx="60" cy="124.500" r="3.500"/>',
    '<path d="M55 118H65L68 125L64 150H56L52 125Z" fill="#ffc40c" stroke="#1b1a1c" stroke-width="2"/>',
    [0.4, 0.6, 0.78, 0.98],
  ],
  mole: ['', '<circle cx="41" cy="80" r="2.200"/>', [0.31, 0.37, 0.51, 0.56]],
};

const portrait = (side) => `
  <defs><pattern id="dots${side}" width="4" height="4" patternUnits="userSpaceOnUse" patternTransform="rotate(28)">
    <circle cx="2" cy="2" r="0.950"/></pattern></defs>
  <path d="M8 152Q12 122 43 113L60 128L77 113Q108 122 112 152Z"/>
  <path d="M43 113L60 128L77 113L72 106H48Z" fill="#efeee8" stroke="#1b1a1c" stroke-width="2"/>
  <path d="M33 52Q30 78 38 95Q46 112 60 113Q74 112 82 95Q90 78 87 52Z" fill="#efeee8" stroke="#1b1a1c" stroke-width="2.500"/>
  <path d="M71 52Q87 52 86 66Q86 88 76 102Q68 110 60 112Q74 90 71 52Z" fill="url(#dots${side})"/>
  <path d="M33 66Q25 62 26 72Q27 82 35 81M87 66Q95 62 94 72Q93 82 85 81" class="line" fill="#efeee8"/>
  <path d="M31 48Q29 10 60 10Q91 10 89 48Q60 38 31 48Z"/>
  <path d="M14 53Q12 47 20 46Q60 34 100 46Q108 47 106 53Q103 58 96 55Q60 44 24 55Q17 58 14 53Z"/>
  ${PARTS.hatband[side]}
  <path d="M38 61Q45 57 52 61" class="line"/>${PARTS.eyebrow[side]}
  <circle cx="46" cy="69" r="3.200"/><circle cx="75" cy="69" r="3.200"/>
  <path d="M60 66Q55 79 57 82Q60 85 64 82" class="line"/>
  ${PARTS.moustache[side]}
  <path d="M55 103Q60 105 65 103" class="line"/>
  ${PARTS.tie[side]}${PARTS.mole[side]}`;

export function twins(left, right, news) {
  [left, right].forEach((holder, side) => {
    holder.innerHTML = `<svg viewBox="0 0 120 152" class="portrait" aria-hidden="true">${portrait(side)}</svg>`;
  });
  const pencil = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  pencil.setAttribute('class', 'overlay');
  right.append(pencil);
  const found = [];
  const total = Object.keys(PARTS).length;
  Object.entries(PARTS).forEach(([name, [, , [l, r, t, b]]]) => {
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
