import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { fileURLToPath } from 'node:url';
import { createServer } from 'vite';
import { personHome } from './person-home.js';

// The page itself, rendered with a synthetic hub. No API or device calls.
let vite;
let hub;
let home;
let render;
let Page;
const stored = Object.getOwnPropertyDescriptor(globalThis, 'localStorage');

const rw = { read: true, write: true };
const lamp = (id, on, extra = {}) => ({
  id,
  native_name: id,
  label: {},
  online: true,
  points: [
    { key: 'on', kind: { type: 'binary' }, access: rw },
    { key: 'brightness', kind: { type: 'numeric', min: 0, max: 100 }, access: rw },
    { key: 'color_temp', unit: 'mired', kind: { type: 'numeric', min: 153, max: 500 }, access: rw },
    { key: 'color', kind: { type: 'text' }, access: rw },
  ],
  state: { on: { value: on, ts: 1 }, brightness: { value: 80, ts: 1 }, color_temp: { value: 250, ts: 1 }, color: { value: '#ffecbb', ts: 1 } },
  ...extra,
});

before(async () => {
  delete globalThis.localStorage;
  globalThis.document = { querySelector: () => null, documentElement: {} };
  vite = await createServer({ root: fileURLToPath(new URL('../../../', import.meta.url)), server: { middlewareMode: true, watch: null, hmr: false }, logLevel: 'error' });
  ({ render } = await vite.ssrLoadModule('svelte/server'));
  ({ hub } = await vite.ssrLoadModule('/src/lib/hub.svelte.js'));
  ({ home } = await vite.ssrLoadModule('/src/maison/lib/home.svelte.js'));
  Page = (await vite.ssrLoadModule('/src/maison/pages/MonEcran.svelte')).default;
});

after(async () => {
  await vite?.close();
  delete globalThis.document;
  if (stored) Object.defineProperty(globalThis, 'localStorage', stored);
});

// Shyrka : le bloc `accueil` d'une page personnelle (en-tête de l'Accueil de
// la maison et seulement les blocs listés).
const card = { id: 'es', title: 'Entrées/Sorties', items: [{ point: 'plug:tree/on', name: 'Portail voiture' }] };
const tree = { id: 'plug:tree', native_name: 'plug', label: {}, online: true, points: [{ key: 'on', kind: { type: 'binary' }, access: rw }], state: { on: { value: false, ts: 1 } } };

function draw(page) {
  hub.devices = { [tree.id]: tree };
  home.config = { cards: [card], scenes: [], people: { alex: { page } } };
  return render(Page, { props: { mine: personHome(home.config, 'alex'), name: 'Alex' } }).body.replace(/<!--.*?-->/g, '');
}

test('le bloc accueil donne l\'en-tête de la maison et seulement ses cartes', () => {
  const html = draw([{ kind: 'accueil', cards: ['custom:es'] }]);
  assert.match(html, /Alex/);
  assert.match(html, /class="notices[ "]/);
  assert.match(html, /Entrées\/Sorties/);
  // Un seul bonjour, pas de réglage de la page de la maison.
  assert.equal(html.match(/<h1/g).length, 1);
  assert.doesNotMatch(html, /class="customise[ "]/);
  assert.match(html, /href="#\/accueil"/);
});

test('sans bloc accueil, la page de la personne garde son propre en-tête', () => {
  const html = draw([{ kind: 'lights', items: [{ id: 'plug:tree', name: 'Sapin' }] }]);
  assert.doesNotMatch(html, /class="notices[ "]/);
  assert.match(html, /page-title/);
});
