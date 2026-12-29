// Small helpers to build the page.

export const $ = (selector, root = document) => root.querySelector(selector);

/** Creates an element: el('p', { class: 'note', onclick }, 'text', child). */
export function el(tag, properties = {}, ...children) {
  const node = document.createElement(tag);
  for (const [name, value] of Object.entries(properties)) {
    if (name.startsWith('on')) node.addEventListener(name.slice(2), value);
    else if (value === true) node.setAttribute(name, '');
    else if (value !== false && value != null) node.setAttribute(name, value);
  }
  node.append(...children.filter((child) => child != null));
  return node;
}

export const count = (number) => Number(number).toLocaleString('en-US');
/** 1005000000n stroops: "100.50". */
export const money = (amount) => (Number(amount) / 1e7).toLocaleString('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 });
/** 19:42 */
export const clock = (date) => date.toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' });
export const short = (text) => `${text.slice(0, 4)}…${text.slice(-4)}`;
/** 0.04: "less than a second". 12.3: "12 seconds". */
export const duration = (seconds) => (seconds < 1 ? 'less than a second' : seconds < 1.5 ? 'one second' : `${seconds.toFixed(0)} seconds`);
export const millions = (number) => `${(number / 1e6).toFixed(1)} M`;
export const calm = () => matchMedia('(prefers-reduced-motion: reduce)').matches;

export async function fetchBytes(path) {
  const response = await fetch(new URL(`../${path}`, import.meta.url));
  if (!response.ok) throw new Error(`${path}: ${response.status}`);
  return new Uint8Array(await response.arrayBuffer());
}
