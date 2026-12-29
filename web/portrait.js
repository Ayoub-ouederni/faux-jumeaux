// The gentlemen of this paper. Each one is the first of every list, except where he is not.
const YELLOW = 'fill="#ffc40c"';

const PARTS = {
  hat: {
    bowler: '<path d="M31 48Q29 10 60 10Q91 10 89 48Q60 38 31 48Z"/>',
    top: '<path d="M37 47L33 5Q60 -1 87 5L83 47Q60 38 37 47Z"/>',
  },
  band: {
    yellow: `<path d="M31 40Q60 32 89 40L90 48Q60 40 30 48Z" ${YELLOW}/>`,
    none: '',
  },
  eyebrow: {
    calm: '<path d="M68 61Q75 57 82 61" class="line"/>',
    raised: '<path d="M68 57Q76 50 83 58" class="line"/>',
  },
  eyes: {
    open: '<circle cx="46" cy="69" r="3.200"/><circle cx="75" cy="69" r="3.200"/>',
    winking: '<path d="M41 70Q46 66 51 70" class="line"/><circle cx="75" cy="69" r="3.200"/>',
    monocle: '<circle cx="46" cy="69" r="3.200"/><circle cx="75" cy="69" r="3.200"/><circle cx="75" cy="69" r="9.500" class="line" stroke-width="2"/><path d="M84 73Q91 92 88 112" class="line thin"/>',
  },
  moustache: {
    curled: '<path d="M60 88Q49 81 38 88Q31 92 27 84Q28 100 45 97Q56 95 60 91Q64 95 75 97Q92 100 93 84Q89 92 82 88Q71 81 60 88Z"/>',
    drooping: '<path d="M60 86Q48 83 38 92Q31 99 27 106Q42 106 50 100Q57 95 60 92Q63 95 70 100Q78 106 93 106Q89 99 82 92Q72 83 60 86Z"/>',
    small: '<path d="M60 87Q52 84 46 90Q45 94 48 95Q55 95 60 92Q65 95 72 95Q75 94 74 90Q68 84 60 87Z"/>',
  },
  chin: {
    shaved: '',
    goatee: '<path d="M51 107Q60 111 69 107Q67 123 60 125Q53 123 51 107Z"/>',
  },
  neck: {
    bow: `<path d="M60 124L46 116L46 133ZM60 124L74 116L74 133Z" ${YELLOW} stroke="#1b1a1c" stroke-width="2"/><circle cx="60" cy="124.500" r="3.500"/>`,
    tie: `<path d="M55 118H65L68 125L64 150H56L52 125Z" ${YELLOW} stroke="#1b1a1c" stroke-width="2"/>`,
  },
  cheek: {
    plain: '',
    mole: '<circle cx="41" cy="80" r="2.200"/>',
    plaster: '<g transform="rotate(-32 40 80)"><rect x="33" y="77" width="14" height="6.500" rx="3" fill="#efeee8" stroke="#1b1a1c" stroke-width="1.800"/><path d="M38 77v6.500M42 77v6.500" class="line thin"/></g>',
  },
  mouth: {
    smile: '<path d="M55 103Q60 105 65 103" class="line"/>',
    pipe: '<path d="M62 103L82 109" class="line"/><path d="M79 105H95L93 117Q87 122 81 117Z"/><path d="M87 100Q83 94 88 89Q93 84 89 78" class="line thin"/>',
  },
};

let drawn = 0;

/** @param {Record<string, string>} look what is not the first of its list: { neck: 'tie' } */
export function portrait(look = {}) {
  const part = (name) => PARTS[name][look[name] ?? Object.keys(PARTS[name])[0]];
  const dots = `dots${++drawn}`;
  return `<svg viewBox="0 0 120 152" class="portrait" aria-hidden="true">
  <defs><pattern id="${dots}" width="4" height="4" patternUnits="userSpaceOnUse" patternTransform="rotate(28)">
    <circle cx="2" cy="2" r="0.950"/></pattern></defs>
  <path d="M8 152Q12 122 43 113L60 128L77 113Q108 122 112 152Z"/>
  <path d="M43 113L60 128L77 113L72 106H48Z" fill="#efeee8" stroke="#1b1a1c" stroke-width="2"/>
  <path d="M33 52Q30 78 38 95Q46 112 60 113Q74 112 82 95Q90 78 87 52Z" fill="#efeee8" stroke="#1b1a1c" stroke-width="2.500"/>
  <path d="M71 52Q87 52 86 66Q86 88 76 102Q68 110 60 112Q74 90 71 52Z" fill="url(#${dots})"/>
  <path d="M33 66Q25 62 26 72Q27 82 35 81M87 66Q95 62 94 72Q93 82 85 81" class="line" fill="#efeee8"/>
  ${part('hat')}
  <path d="M14 53Q12 47 20 46Q60 34 100 46Q108 47 106 53Q103 58 96 55Q60 44 24 55Q17 58 14 53Z"/>
  ${part('band')}
  <path d="M38 61Q45 57 52 61" class="line"/>${part('eyebrow')}
  ${part('eyes')}
  <path d="M60 66Q55 79 57 82Q60 85 64 82" class="line"/>
  ${part('moustache')}
  ${part('mouth')}
  ${part('chin')}
  ${part('neck')}${part('cheek')}</svg>`;
}
