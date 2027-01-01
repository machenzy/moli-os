// A display (home.json `displays.<name>`): a screen nobody touches — a TV in
// screensaver mode, a wall tablet — shown at `#/affichage/<name>`. A
// slideshow on the left (when there is one), and on the right the Accueil's
// header, its alerts, the cards the house chose for this screen, and Moli's
// last word at the bottom. Read only: the page sends no command.
// Pure, tested in affichage.test.js.
//
// {
//   "displays": {
//     "tele_cuisine": {
//       "theme": "auto",                      // auto | day | night
//       "scale": "auto",                      // auto (as on a 1920 px screen) or 0.3 to 2
//       "header": { "date": true, "greeting": true, "clock": true },
//       "alerts": true,
//       "cards": ["weather", { "card": "plan", "layer": "temperature", "view": "top" }, "custom:entrees"],
//       "announcements": true,
//       "slideshow": { "enabled": true, "title": "", "mode": "single", "seconds": 30,
//                      "shuffle": true, "size": "large", "source": "http://192.168.1.20:8797" }
//     }
//   }
// }

import { LAYERS } from '../plan/vivant.js';

/** A card's room on the display: one column, the whole row, two rows, or both. */
export const CARD_SIZES = ['small', 'wide', 'tall', 'large'];
/** The plan's card: what it shows and from where (the Plan page's words). */
export const PLAN_LAYERS = LAYERS.map((l) => l.id);
export const PLAN_VIEWS = ['3d', 'top'];
export const THEMES = ['auto', 'day', 'night'];
export const SLIDE_MODES = ['single', 'mosaic'];
/** The slideshow's share of the width. */
export const SLIDE_SIZES = { small: 40, medium: 50, large: 60 };

const DEFAULT_SECONDS = 30;

const isObject = (v) => !!v && typeof v === 'object' && !Array.isArray(v);
const own = (o, key) => (isObject(o) && Object.hasOwn(o, key) ? o[key] : undefined);
const flag = (v, otherwise) => (typeof v === 'boolean' ? v : otherwise);
const oneOf = (v, list, otherwise) => (list.includes(v) ? v : otherwise);

/** A display's name in the address: letters, digits, `_` and `-`. */
export const displayName = (text) => (typeof text === 'string' && /^[a-z0-9][a-z0-9_-]{0,39}$/i.test(text) ? text : null);

/** Where the photos come from: the address of a photo service on the house's
 *  network (`<source>/photos.json`), as for the wall (`&photos=`), or ''. */
export function photoSource(text) {
  // « moli » : the folder Moli serves itself (MOLI_AFFICHAGE_PHOTOS, /photos).
  if (typeof text === 'string' && text.trim() === 'moli') return '/api/affichage';
  const u = typeof text === 'string' ? text.trim().replace(/\/+$/, '') : '';
  return /^https?:\/\/(localhost|127\.0\.0\.1|192\.168\.\d{1,3}\.\d{1,3}|10\.\d{1,3}\.\d{1,3}\.\d{1,3}|172\.(1[6-9]|2\d|3[01])\.\d{1,3}\.\d{1,3}|[a-z0-9-]+\.local)(:\d{1,5})?$/i.test(u)
    ? u
    : '';
}

/** One card: `"energy"` or `{ "card": "energy", "size": "wide" }`. `wide`
 *  (from the Accueil's registry) gives the default size. Null when unreadable. */
function card(entry, wide) {
  const id = typeof entry === 'string' ? entry : own(entry, 'card');
  if (typeof id !== 'string' || !/^[a-z][a-z0-9:_-]{0,60}$/.test(id)) return null;
  const size = oneOf(own(entry, 'size'), CARD_SIZES, wide(id) ? 'wide' : 'small');
  if (id !== 'plan') return { id, size };
  return { id, size, layer: oneOf(own(entry, 'layer'), PLAN_LAYERS, PLAN_LAYERS[0]), view: oneOf(own(entry, 'view'), PLAN_VIEWS, PLAN_VIEWS[0]) };
}

function slideshow(s) {
  const seconds = Number(own(s, 'seconds'));
  const title = own(s, 'title');
  return {
    enabled: flag(own(s, 'enabled'), false),
    title: typeof title === 'string' ? title.slice(0, 80) : '',
    mode: oneOf(own(s, 'mode'), SLIDE_MODES, 'mosaic'),
    seconds: Number.isFinite(seconds) ? Math.min(3600, Math.max(5, Math.round(seconds))) : DEFAULT_SECONDS,
    shuffle: flag(own(s, 'shuffle'), false),
    size: oneOf(own(s, 'size'), Object.keys(SLIDE_SIZES), 'large'),
    source: photoSource(own(s, 'source')),
  };
}

/** The names of the house's displays, in its order. */
export function displayNames(config) {
  const all = own(config, 'displays');
  return isObject(all) ? Object.keys(all).filter((n) => displayName(n) && isObject(all[n])) : [];
}

/** The display asked for (the first one when no name is given), made safe,
 *  or null when the house has none by that name. `wide(id)`: whether the
 *  Accueil draws that card across its page (its default size here). */
export function displayOf(config, name, wide = () => false) {
  const names = displayNames(config);
  const chosen = name ? names.find((n) => n === name) : names[0];
  if (!chosen) return null;
  const d = config.displays[chosen];
  const header = own(d, 'header');
  const seen = new Set();
  const cards = (Array.isArray(d.cards) ? d.cards : [])
    .map((c) => card(c, wide))
    .filter((c) => c && !seen.has(c.id) && seen.add(c.id));
  return {
    name: chosen,
    theme: oneOf(d.theme, THEMES, 'auto'),
    scale: d.scale === 'auto' ? 'auto' : Number.isFinite(d.scale) ? Math.min(2, Math.max(0.3, d.scale)) : 1,
    header: {
      date: flag(own(header, 'date'), true),
      greeting: flag(own(header, 'greeting'), true),
      clock: flag(own(header, 'clock'), true),
    },
    alerts: flag(d.alerts, true),
    announcements: flag(d.announcements, false),
    cards,
    slideshow: slideshow(own(d, 'slideshow')),
  };
}

/** The order the photos are shown in: as listed, or shuffled with `random`
 *  (a function giving [0, 1), Math.random by default). */
export function photoOrder(urls, shuffle, random = Math.random) {
  const list = [...new Set(urls.filter((u) => typeof u === 'string' && u))];
  if (!shuffle) return list;
  for (let i = list.length - 1; i > 0; i--) {
    const j = Math.floor(random() * (i + 1));
    [list[i], list[j]] = [list[j], list[i]];
  }
  return list;
}

/** How many photos the next composition takes: one in `single` mode, else
 *  one to three, varied from one round to the next (as on the wall). */
export const photosPerRound = (mode, round, available) =>
  Math.min(mode === 'single' ? 1 : [2, 1, 3, 2, 3, 1][round % 6], available);

/** The zoom of the right side: a number as given, or for `auto` the screen
 *  drawn as if it were 1920 px wide (a TV that says 960 px: 0.5). */
export const zoomFor = (scale, width) =>
  scale === 'auto' ? (Number.isFinite(width) && width > 0 ? Math.round((width / 1920) * 100) / 100 : 1) : scale;

/** The newest sentence a speaker is saying aloud (its `speaking` point),
 *  newer than `after` (ms): `{ id, message, ts }`, or null. */
export function lastSpoken(devices, after = 0) {
  let best = null;
  for (const d of Object.values(devices ?? {})) {
    const p = d?.state?.speaking;
    if (typeof p?.value !== 'string' || !p.value.trim() || !(p.ts > after) || (best && p.ts <= best.ts)) continue;
    best = { id: d.id, message: p.value.trim(), ts: p.ts };
  }
  return best;
}
