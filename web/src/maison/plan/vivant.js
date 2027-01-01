// What the living plan says of each room (« Épuré »): its temperature and
// humidity, its lights, what opens in it, and which devices each layer
// shows. Pure: the page gives the devices and how to read them.

import { area, inside } from './geometry.js';

/** What the plan shows, one at a time. The first is where it starts. */
export const LAYERS = [
  { id: 'essentiel', icon: 'home' },
  { id: 'temperature', icon: 'thermometer' },
  { id: 'lumieres', icon: 'light' },
  { id: 'ouvertures', icon: 'door' },
  { id: 'tout', icon: 'map' },
];

/** A measure older than this no longer speaks for the room. */
export const STALE_MS = 6 * 3600 * 1000;

/** The scale of the colours, °C: blue at the start, orange at the end. */
export const SCALE = [17, 20, 23];

const OUTDOOR = new Set(['garden', 'deck', 'pool', 'terrace', 'driveway']);
export const isOutdoor = (room) => OUTDOOR.has(room.kind);
/** Rooms worth a name and a place in the bar (not a stairwell's hole). */
export const shownRooms = (floor) => (floor.rooms ?? []).filter((r) => r.kind !== 'void' && r.kind !== 'roof');

const TEMPERATURE = ['temperature', 'temp_current', 'local_temperature', 'va_temperature'];
const HUMIDITY = ['humidity', 'humidity_value', 'va_humidity'];

function sample(d, keys) {
  for (const key of keys) {
    const s = d.state?.[key];
    if (typeof s?.value === 'number') return s;
  }
  return null;
}

/** Which room of the plan each placed device is in: the smallest around it. */
export function owners(floor) {
  const out = new Map();
  const rooms = shownRooms(floor).map((r) => ({ r, a: area(r.poly) }));
  for (const s of floor.devices ?? []) {
    const around = rooms.filter(({ r }) => inside(r.poly, s.x, s.y));
    if (around.length) out.set(s.id, around.reduce((p, q) => (q.a < p.a ? q : p)).r.id);
  }
  return out;
}

/** The devices of each room of the plan: those placed in it, then those not
 *  placed whose Moli room it is. */
export function byRoom(floor, devices, roomOf) {
  const owner = owners(floor);
  const placed = new Set((floor.devices ?? []).map((s) => s.id));
  const rooms = shownRooms(floor);
  const out = new Map(rooms.map((r) => [r.id, []]));
  for (const d of Object.values(devices)) {
    let id = owner.get(d.id);
    if (!id && !placed.has(d.id)) {
      const name = roomOf(d);
      id = name ? rooms.find((r) => r.room === name)?.id : null;
    }
    if (id) out.get(id)?.push(d);
  }
  return out;
}

/** A room's door and window sensors: those of its Moli room, since one is
 *  often placed on the wall or just outside; without one, those placed in it. */
export function doorsOf(room, placed, devices, isContact, roomOf) {
  if (!room.room) return placed.filter((d) => isContact(d) && !roomOf(d));
  return Object.values(devices).filter((d) => isContact(d) && roomOf(d) === room.room);
}

/** A room's measure: the mean of its fresh probes, else the last one known
 *  (`stale`, with when), else null. `ignore`: what reads something else than
 *  the room's air (a plant's pot, a forecast). */
export function climateOf(list, now, ignore = () => false) {
  const fresh = [];
  const old = [];
  const humid = [];
  for (const d of list) {
    if (ignore(d)) continue;
    const t = sample(d, TEMPERATURE);
    if (!t) continue;
    const h = sample(d, HUMIDITY);
    if (d.online === false || (t.ts && now - t.ts > STALE_MS)) {
      old.push({ t: t.value, h: h?.value ?? null, ts: t.ts ?? null });
      continue;
    }
    fresh.push(t.value);
    if (h) humid.push(h.value);
  }
  const mean = (v) => (v.length ? v.reduce((a, b) => a + b, 0) / v.length : null);
  if (fresh.length) return { t: mean(fresh), h: mean(humid), stale: false, ts: null };
  if (!old.length) return null;
  const last = old.reduce((a, b) => ((b.ts ?? 0) > (a.ts ?? 0) ? b : a));
  return { t: last.t, h: last.h, stale: true, ts: last.ts };
}

const rgb = (hex) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
const mix = (a, b, k) => `#${rgb(a).map((v, i) => Math.round(v + (rgb(b)[i] - v) * k).toString(16).padStart(2, '0')).join('')}`;

/** The colour of a temperature on a [cold, middle, hot] palette. */
export function heat(t, [cold, mid, hot]) {
  const [lo, half, hi] = SCALE;
  if (t <= half) return mix(cold, mid, Math.max(0, (t - lo) / (half - lo)));
  return mix(mid, hot, Math.min(1, (t - half) / (hi - half)));
}

/** How far (cm) a point is from a box. */
function gap(o, x, y) {
  const dx = Math.max(o.x - x, 0, x - (o.x + o.w));
  const dy = Math.max(o.y - y, 0, y - (o.y + o.h));
  return Math.hypot(dx, dy);
}

/** Which opening each shutter or door sensor belongs to: the nearest one, no
 *  further than an arm's length (nobody has to declare it). `kindOf(id)`:
 *  'cover', 'contact' or null. Per opening: { cover, contact } ids. */
export function openingLinks(floor, kindOf, reach = 120) {
  const links = (floor.openings ?? []).map(() => ({ cover: null, contact: null }));
  for (const s of floor.devices ?? []) {
    const kind = kindOf(s.id);
    if (!kind) continue;
    let best = -1;
    let d = reach;
    (floor.openings ?? []).forEach((o, i) => {
      const g = gap(o, s.x, s.y);
      if (g <= d && !links[i][kind]) {
        d = g;
        best = i;
      }
    });
    if (best >= 0) links[best][kind] = s.id;
  }
  return links;
}

const ACTS = new Set(['light', 'group', 'plug', 'cover', 'impulse', 'climate', 'alarm']);

/** Whether a layer shows a device. `f`: { kind, contact, abnormal }. What is
 *  not normal shows on every layer. */
export function shows(layer, f) {
  if (layer === 'tout' || f.abnormal) return true;
  if (layer === 'lumieres') return f.kind === 'light' || f.kind === 'group';
  if (layer === 'ouvertures') return f.kind === 'cover' || f.kind === 'impulse' || f.contact;
  if (layer === 'essentiel') return ACTS.has(f.kind);
  return false;
}

/** Whether a device says something on a display, where nobody can touch it: a
 *  lamp that is lit, a door left open, an alarm; one at rest is only a button.
 *  A shutter is drawn in its window, and has its token on its own layer.
 *  `f`: { kind, lit, open, alarm, thirsty, online, power }. */
export function speaks(layer, f) {
  if (f.alarm || f.open || f.thirsty) return true;
  if (f.online === false) return false;
  if (layer === 'ouvertures' || layer === 'tout') return true;
  return Boolean(f.lit) && !(f.kind === 'plug' && typeof f.power === 'number' && f.power < 1);
}

/** An icon for what `deviceKind` leaves as a sensor, from what it reads
 *  rather than from its name; null when nothing says more. */
export function sensorIcon(d, kind) {
  const has = (key) => d.points.some((p) => p.key === key);
  const means = (semantic) => d.points.some((p) => p.semantic === semantic);
  if (kind === 'impulse') return /garage|porte|door/i.test(d.label?.name || d.native_name || '') ? 'garage' : 'gate';
  if (kind === 'vacuum') return 'robot-vacuum';
  if (kind === 'mower') return 'robot-mower';
  if (kind === 'alarm') return 'shield';
  if (has('announce') || has('say')) return 'speaker';
  if (has('contact') || has('doorcontact_state')) return 'door';
  if (means('occupancy') || has('presence')) return 'motion';
  if (means('press') || (has('action') && has('battery'))) return 'remote';
  if (has('weather_code') || has('uv_index')) return 'sun-angle';
  if (has('illuminance') || means('illuminance')) return 'sun';
  if (d.id.startsWith('proxmox:') || (has('cpu') && has('memory'))) return 'server';
  return null;
}

/** Puts labels on screen without two of them, or a label and a token, one
 *  over the other. `items`: { id, w, h, spots: [[x, y]…] } the most important
 *  first, `taken`: boxes already there. A label with no free spot is left
 *  out (its room stays in the bar). Boxes: { x, y, w, h }, top left. */
export function declutter(items, taken = [], pad = 3) {
  const boxes = [...taken];
  const out = new Map();
  const free = (b) => boxes.every((o) => b.x + b.w + pad <= o.x || o.x + o.w + pad <= b.x || b.y + b.h + pad <= o.y || o.y + o.h + pad <= b.y);
  for (const it of items) {
    for (const [x, y] of it.spots) {
      const b = { x: x - it.w / 2, y: y - it.h / 2, w: it.w, h: it.h };
      if (!free(b)) continue;
      boxes.push(b);
      out.set(it.id, [x, y]);
      break;
    }
  }
  return out;
}
