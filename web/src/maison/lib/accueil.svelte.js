// The home page of the house: its blocks and their order are the house's
// (home.json `home`, the same on every screen, changed from the page's
// editor through PUT /api/home/cards). Only the lights that get a big button
// stay this device's choice.
import { savePref, placeOrder } from './home.svelte.js';
import { homeList } from './home-cards.js';

const KEY = 'moli.accueil';

/** Every block of the home page, in the house's order. `wide` ones take the
 *  main column, `tiny` ones sit two abreast on a phone. */
export const BLOCKS = [
  { id: 'warmth', wide: true },
  { id: 'weather' },
  { id: 'lights', wide: true },
  { id: 'scenes', wide: true },
  { id: 'mood', wide: true },
  { id: 'energy' },
  { id: 'charts' },
  { id: 'routines' },
  { id: 'climate', wide: true },
  { id: 'robot' },
  { id: 'doorbell' },
  { id: 'remote', tiny: true },
  { id: 'outside', tiny: true },
];

/** A block's id from its name in `home` (the outside is `outdoor` there). */
const fromName = (n) => (n === 'outdoor' ? 'outside' : n);
/** A block's name in `home`. */
const toName = (id) => (id === 'outside' ? 'outdoor' : id);

/** A block's place and size: one of [`BLOCKS`], or one of the house's own
 *  cards (`custom:<id>`, in the side column). */
const meta = (id) => BLOCKS.find((b) => b.id === id) ?? { id };

/** Every block the house could show: its own cards first, then the others. */
export function allBlocks(cardIds = []) {
  return [...cardIds.map((id) => `custom:${id}`), ...BLOCKS.map((b) => b.id)];
}

/** The house's blocks, in its order: exactly the ones home.json `home`
 *  lists, else every block. */
export function houseBlocks(home, cardIds = []) {
  const listed = homeList(home, cardIds);
  return listed ? listed.map(fromName) : allBlocks(cardIds);
}

function load() {
  try {
    const saved = JSON.parse(localStorage.getItem(KEY) ?? 'null');
    if (saved && typeof saved === 'object' && Array.isArray(saved.lights)) {
      return { lights: saved.lights.filter((x) => typeof x === 'string') };
    }
  } catch {
    /* unreadable: the house's lights */
  }
  return { lights: null };
}

export const accueil = $state(load());

function save() {
  savePref(KEY, JSON.stringify({ lights: accueil.lights }));
}

/** The blocks shown, with their place and size. */
export function ordered(shown) {
  return shown.map(meta);
}

/** Moves a block one place up (-1) or down (+1) among the shown ones: the
 *  house's list, saved for every screen. `listed`: the house's blocks (some
 *  may have nothing to show now and stay where they are); `shown`: the ones
 *  on the page. */
export function move(id, delta, listed, shown) {
  const at = shown.indexOf(id);
  const other = shown[at + delta];
  if (at < 0 || !other) return;
  const ids = [...listed];
  const i = ids.indexOf(id);
  const j = ids.indexOf(other);
  [ids[i], ids[j]] = [ids[j], ids[i]];
  return placeOrder(ids.map(toName));
}

/** Takes a block off the house's page, or puts it back at the end. */
export function setHidden(id, hide, listed) {
  const ids = listed.filter((x) => x !== id);
  if (!hide) ids.push(id);
  return placeOrder(ids.map(toName));
}

/** Adds or removes a light's big button (`current`: the ids shown now). */
export function toggleLight(id, current) {
  accueil.lights = current.includes(id) ? current.filter((x) => x !== id) : [...current, id];
  save();
}

/** Back to the house's lights on this screen. */
export function reset() {
  accueil.lights = null;
  save();
}

export const customised = () => accueil.lights !== null;
