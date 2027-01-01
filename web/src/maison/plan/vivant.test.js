import { test } from 'node:test';
import assert from 'node:assert/strict';
import { byRoom, climateOf, declutter, doorsOf, heat, openingLinks, sensorIcon, shows, speaks, STALE_MS } from './vivant.js';

const square = (x, y, s) => [[x, y], [x + s, y], [x + s, y + s], [x, y + s]];
const floor = {
  rooms: [
    { id: 'salon', name: 'Salon', kind: 'living', room: 'Salon', poly: square(0, 0, 500) },
    { id: 'bain', name: 'Bain', kind: 'bath', poly: square(500, 0, 200) },
    { id: 'vide', name: 'Vide', kind: 'void', poly: square(0, 0, 100) },
  ],
  openings: [
    { kind: 'bay', x: 100, y: -15, w: 200, h: 15 },
    { kind: 'window', x: 400, y: -15, w: 60, h: 15 },
  ],
  devices: [
    { id: 'probe', x: 250, y: 250 },
    { id: 'volet', x: 120, y: 30 },
    { id: 'baie', x: 200, y: 20 },
    { id: 'loin', x: 250, y: 400 },
  ],
};
const probe = (id, t, extra = {}) => ({ id, points: [], online: true, state: { temperature: { value: t, ts: 1000 }, humidity: { value: 50, ts: 1000 } }, ...extra });

test('a device is where it was placed, else in its Moli room', () => {
  const devices = { probe: probe('probe', 20), libre: probe('libre', 22), perdu: probe('perdu', 9) };
  const rooms = byRoom(floor, devices, (d) => (d.id === 'libre' ? 'Salon' : d.id === 'probe' ? 'Bain' : null));
  assert.deepEqual(rooms.get('salon').map((d) => d.id), ['probe', 'libre']);
  assert.deepEqual(rooms.get('bain'), []);
  assert.equal(rooms.has('vide'), false);
});

test('a door sensor placed outside still speaks for its room', () => {
  const devices = { porte: { id: 'porte', room: 'Garage' }, lampe: { id: 'lampe', room: 'Garage' }, libre: { id: 'libre' } };
  const contact = (d) => d.id !== 'lampe';
  const ids = (room, placed) => doorsOf(room, placed, devices, contact, (d) => d.room ?? null).map((d) => d.id);
  assert.deepEqual(ids({ room: 'Garage' }, []), ['porte']);
  assert.deepEqual(ids({}, [devices.porte, devices.libre]), ['libre']);
});

test('fresh probes speak for the room, a silent one only when alone, and says so', () => {
  assert.equal(climateOf([], 0), null);
  assert.deepEqual(climateOf([probe('a', 20), probe('b', 22), probe('c', 2, { online: false })], 2000), { t: 21, h: 50, stale: false, ts: null });
  assert.equal(climateOf([probe('c', 2, { online: false })], 2000).stale, true);
  assert.equal(climateOf([probe('a', 20)], 1000 + STALE_MS + 1).stale, true);
  assert.equal(climateOf([probe('pot', 20)], 2000, () => true), null);
});

test('the colours stop at both ends of the scale', () => {
  const p = ['#0000ff', '#ffffff', '#ff0000'];
  assert.equal(heat(5, p), '#0000ff');
  assert.equal(heat(20, p), '#ffffff');
  assert.equal(heat(35, p), '#ff0000');
});

test('a shutter and a door sensor find their opening, the far one none', () => {
  const kinds = { volet: 'cover', baie: 'contact', loin: 'cover' };
  assert.deepEqual(openingLinks(floor, (id) => kinds[id] ?? null), [{ cover: 'volet', contact: 'baie' }, { cover: null, contact: null }]);
});

test('each layer shows its devices, and always what is not normal', () => {
  const lamp = { kind: 'light' };
  const door = { kind: 'sensor', contact: true };
  assert.equal(shows('temperature', lamp), false);
  assert.equal(shows('lumieres', lamp), true);
  assert.equal(shows('ouvertures', door), true);
  assert.equal(shows('essentiel', door), false);
  assert.equal(shows('temperature', { ...door, abnormal: true }), true);
  assert.equal(shows('tout', { kind: 'sensor' }), true);
});

test('on a display, only what is lit, open or wrong has a token', () => {
  assert.equal(speaks('essentiel', { kind: 'light', lit: true }), true);
  assert.equal(speaks('essentiel', { kind: 'light', lit: false }), false);
  assert.equal(speaks('essentiel', { kind: 'light', lit: true, online: false }), false);
  assert.equal(speaks('essentiel', { kind: 'plug', lit: true, power: 0 }), false);
  assert.equal(speaks('essentiel', { kind: 'plug', lit: true, power: 40 }), true);
  assert.equal(speaks('temperature', { kind: 'sensor', open: true }), true);
  assert.equal(speaks('essentiel', { kind: 'cover' }), false);
  assert.equal(speaks('ouvertures', { kind: 'cover' }), true);
});

test('a sensor is drawn by what it reads', () => {
  const d = (points, extra = {}) => ({ id: 'z2m:0x1', points, ...extra });
  assert.equal(sensorIcon(d([{ key: 'illuminance' }]), 'sensor'), 'sun');
  assert.equal(sensorIcon(d([{ key: 'illuminance' }, { key: 'presence', semantic: 'occupancy' }]), 'sensor'), 'motion');
  assert.equal(sensorIcon(d([{ key: 'action', semantic: 'press' }]), 'sensor'), 'remote');
  assert.equal(sensorIcon(d([], { native_name: 'Portail' }), 'impulse'), 'gate');
  assert.equal(sensorIcon(d([{ key: 'mystery' }]), 'sensor'), null);
});

test('labels never cover one another: the next spot, else none', () => {
  const at = declutter([
    { id: 'a', w: 100, h: 40, spots: [[100, 100]] },
    { id: 'b', w: 100, h: 40, spots: [[120, 100], [120, 160]] },
    { id: 'c', w: 100, h: 40, spots: [[110, 110]] },
  ]);
  assert.deepEqual([...at], [['a', [100, 100]], ['b', [120, 160]]]);
});
