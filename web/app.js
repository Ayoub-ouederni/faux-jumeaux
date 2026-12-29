// Puts the pages together.
import { PROGRAMS } from '../js/setup.mjs';
import { TESTNET } from '../js/stellar.mjs';
import { CheatsPage } from './cheats.js';
import { Coupon } from './coupon.js';
import { $, clock, el, fetchBytes, money } from './dom.js';
import { DrawingPage } from './drawing.js';
import { FilmPage } from './film.js';
import { LineupPage } from './lineup.js';
import { PicturesPage } from './pictures.js';
import { Purse } from './purse.js';
import { twins } from './twins.js';
import { YoursPage } from './yours.js';

const PAGES = { drawings: DrawingPage, lineup: LineupPage, pictures: PicturesPage, film: FilmPage, cheats: CheatsPage, yours: YoursPage };

async function start() {
  twins($('.twins-left'), $('.twins-right'), $('.twins-news'));
  $('.date').textContent = new Date().toLocaleDateString('en-GB', { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' });
  // The solution is printed upside down. Turning the page is allowed.
  $('.solution').addEventListener('click', ({ currentTarget }) => {
    currentTarget.setAttribute('aria-pressed', currentTarget.classList.toggle('is-turned'));
  });

  const json = async (path) => (await fetch(new URL(`../${path}`, import.meta.url))).json();
  const loaded = new Map();
  /** Programs by name, each fetched when it is first needed. */
  const programs = async (names) => {
    for (const name of names) if (!loaded.has(name)) loaded.set(name, fetchBytes(`programs/built/${name}.fj`));
    return Object.fromEntries(await Promise.all(names.map(async (name) => [name, await loaded.get(name)])));
  };
  const [record, { transactions: evidence }, wasm, files] = await Promise.all([
    json('deployments/testnet.json'), json('deployments/evidence.json'), fetchBytes('js/machine.wasm'), programs(PROGRAMS),
  ]);
  const purse = new Purse(record);
  const coupon = new Coupon($('.coupon'), purse);
  const world = { files, programs, evidence, wasm, coupon, purse };

  $('.contract-link').href = `${TESTNET.explorer}/contract/${record.contract}`;
  purse.addEventListener('balance', ({ detail }) => {
    const balance = $('.balance');
    const before = Number(balance.dataset.value ?? detail);
    balance.dataset.value = String(detail);
    balance.textContent = money(detail);
    if (Number(detail) > before + 1e7) {
      balance.classList.remove('has-won');
      void balance.offsetWidth;
      balance.classList.add('has-won');
    }
  });
  purse.addEventListener('pending', ({ detail }) => {
    $('.pending').replaceChildren(...detail.map(({ amount, until }) =>
      el('li', {}, el('b', {}, `${money(amount)} more at ${clock(until)}`), ', unless somebody proves your long claim false. Leave this page open.')));
  });
  purse.addEventListener('wire', ({ detail: { what, hash, at } }) => {
    const time = at.toLocaleTimeString('en-GB');
    const wire = $('.wire');
    wire.prepend(el('li', {}, el('time', {}, time), ' ', what, hash
      ? el('a', { href: `${TESTNET.explorer}/tx/${hash}`, target: '_blank', rel: 'noopener', 'aria-label': `See transaction ${hash}` }, 'tx')
      : null));
    wire.classList.toggle('is-long', wire.scrollHeight > wire.clientHeight);
    $('.wire-empty').hidden = true;
  });

  const pages = {};
  const open = () => {
    const name = location.hash.slice(1) in PAGES ? location.hash.slice(1) : 'drawings';
    for (const section of document.querySelectorAll('.page')) section.hidden = section.id !== `page-${name}`;
    for (const link of document.querySelectorAll('nav a')) {
      if (link.hash === `#${name}`) link.setAttribute('aria-current', 'page');
      else link.removeAttribute('aria-current');
    }
    document.body.dataset.page = name;
    pages[name] ??= new PAGES[name]($(`#page-${name}`), world);
    Promise.resolve(pages[name].ready).then(() => pages[name].show());
  };
  addEventListener('hashchange', open);
  open();
  document.body.classList.add('is-ready');
}

start().catch((error) => {
  $('.trouble').hidden = false;
  $('.trouble').textContent = `This page could not start: ${error.message}. Open it with "node demo.mjs".`;
});
