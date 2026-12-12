import { test } from 'node:test';
import assert from 'node:assert/strict';
import { houseOf, houseEntry, replaceable } from './house-calendar.js';

const data = {
  calendars: [
    { id: 'vacances', name: 'Vacances scolaires', instance: 'calendrier', online: false, events: [{ name: 'Vacances de Noël', first: '2026-12-19', last: '2027-01-03' }] },
    { id: 'maison', name: 'Maison', instance: 'calendrier', online: false, managed: true, events: [{ uid: 'u1', name: 'Congés', first: '2026-12-21', last: '2026-12-24', quiet: true }] },
    { id: 'perso', name: 'Perso', instance: 'calendrier', online: true, events: [] },
  ],
};

test('the house calendar is the managed one', () => {
  assert.equal(houseOf(data).id, 'maison');
  assert.equal(houseOf({ calendars: [] }), null);
  assert.equal(houseOf(null), null);
});

test('a file may replace the declared calendars, not the online ones', () => {
  assert.deepEqual(replaceable(data).map((c) => c.id), ['vacances', 'maison']);
});

test('an agenda event is matched to its house event', () => {
  const e = { instance: 'calendrier', calendar: 'maison', name: ' congés ', start: '2026-12-21', end: '2026-12-25', calendars: ['calendrier:maison'] };
  const found = houseEntry(data, e);
  assert.equal(found.uid, 'u1');
  assert.equal(found.last, '2026-12-24');
  assert.equal(found.quiet, true);
  assert.equal(found.instance, 'calendrier');
});

test('other calendars and unknown events are left alone', () => {
  assert.equal(houseEntry(data, { instance: 'calendrier', calendar: 'vacances', name: 'Vacances de Noël', start: '2026-12-19' }), null);
  assert.equal(houseEntry(data, { instance: 'calendrier', calendar: 'maison', name: 'Autre', start: '2026-12-21' }), null);
  assert.equal(houseEntry(data, null), null);
});
