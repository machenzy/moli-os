import { test } from 'node:test';
import assert from 'node:assert/strict';
import { lastSpoken, zoomFor, displayName, displayNames, displayOf, photoOrder, photoSource, photosPerRound } from './affichage.js';

const config = {
  displays: {
    tele_cuisine: {
      theme: 'night',
      scale: 3,
      header: { clock: false },
      alerts: false,
      announcements: true,
      cards: ['weather', { card: 'energy', size: 'large' }, { card: 'climate' }, 'custom:entrees', 'weather', { card: 'Bad id' }, 42, { size: 'wide' }],
      slideshow: { enabled: true, title: 'Tableaux', mode: 'single', seconds: 2, shuffle: true, size: 'medium', source: 'http://192.168.1.20:8797/' },
    },
    salon: {},
    'bad name!': {},
    nothing: 'x',
  },
};
const wide = (id) => id === 'climate';

test('a display by its name, made safe', () => {
  const d = displayOf(config, 'tele_cuisine', wide);
  assert.equal(d.name, 'tele_cuisine');
  assert.equal(d.theme, 'night');
  assert.equal(d.scale, 2);
  assert.deepEqual(d.header, { date: true, greeting: true, clock: false });
  assert.equal(d.alerts, false);
  assert.equal(d.announcements, true);
  assert.deepEqual(d.cards, [
    { id: 'weather', size: 'small' },
    { id: 'energy', size: 'large' },
    { id: 'climate', size: 'wide' },
    { id: 'custom:entrees', size: 'small' },
  ]);
  assert.deepEqual(d.slideshow, { enabled: true, title: 'Tableaux', mode: 'single', seconds: 5, shuffle: true, size: 'medium', source: 'http://192.168.1.20:8797' });
});

test('the plan: its layer and its point of view, the essentials in 3D otherwise', () => {
  const cards = (...c) => displayOf({ displays: { a: { cards: c } } }, 'a').cards;
  assert.deepEqual(cards('plan'), [{ id: 'plan', size: 'small', layer: 'essentiel', view: '3d' }]);
  assert.deepEqual(cards({ card: 'plan', size: 'tall', layer: 'temperature', view: 'top' }), [{ id: 'plan', size: 'tall', layer: 'temperature', view: 'top' }]);
  assert.deepEqual(cards({ card: 'plan', layer: 'x', view: 2 }), [{ id: 'plan', size: 'small', layer: 'essentiel', view: '3d' }]);
});

test('defaults: everything in the header, alerts on, no slideshow, no announcements', () => {
  const d = displayOf(config, 'salon');
  assert.equal(d.theme, 'auto');
  assert.equal(d.scale, 1);
  assert.deepEqual(d.header, { date: true, greeting: true, clock: true });
  assert.equal(d.alerts, true);
  assert.equal(d.announcements, false);
  assert.deepEqual(d.cards, []);
  assert.deepEqual(d.slideshow, { enabled: false, title: '', mode: 'mosaic', seconds: 30, shuffle: false, size: 'large', source: '' });
});

test('no name: the first display; an unknown name or no displays: none', () => {
  assert.equal(displayOf(config, '').name, 'tele_cuisine');
  assert.equal(displayOf(config, 'garage'), null);
  assert.equal(displayOf({}, ''), null);
  assert.equal(displayOf(null, 'x'), null);
  assert.deepEqual(displayNames(config), ['tele_cuisine', 'salon']);
});

test('names and photo sources', () => {
  assert.equal(displayName('tele_cuisine'), 'tele_cuisine');
  assert.equal(displayName('../x'), null);
  assert.equal(photoSource('http://nas.local:8797'), 'http://nas.local:8797');
  assert.equal(photoSource('https://photos.example.com'), '');
  assert.equal(photoSource('javascript:alert(1)'), '');
});

test('photo order and how many per round', () => {
  assert.deepEqual(photoOrder(['a', 'b', 'a', '', 'c'], false), ['a', 'b', 'c']);
  const shuffled = photoOrder(['a', 'b', 'c', 'd'], true, () => 0);
  assert.deepEqual([...shuffled].sort(), ['a', 'b', 'c', 'd']);
  assert.notDeepEqual(shuffled, ['a', 'b', 'c', 'd']);
  assert.equal(photosPerRound('single', 2, 10), 1);
  assert.deepEqual([0, 1, 2].map((r) => photosPerRound('mosaic', r, 10)), [2, 1, 3]);
  assert.equal(photosPerRound('mosaic', 2, 2), 2);
});

test('the zoom: as given, or auto from the screen width', () => {
  assert.equal(displayOf({ displays: { a: { scale: 'auto' } } }, 'a').scale, 'auto');
  assert.equal(displayOf({ displays: { a: { scale: 0.1 } } }, 'a').scale, 0.3);
  assert.equal(zoomFor('auto', 960), 0.5);
  assert.equal(zoomFor('auto', 1920), 1);
  assert.equal(zoomFor('auto', 0), 1);
  assert.equal(zoomFor(0.8, 960), 0.8);
});

test('the newest sentence a speaker says aloud', () => {
  const devices = {
    a: { id: 'a', state: { speaking: { value: 'Bonjour', ts: 10 } } },
    b: { id: 'b', state: { speaking: { value: ' À table ! ', ts: 20 } } },
    c: { id: 'c', state: { speaking: { value: null, ts: 30 } } },
    d: { id: 'd', state: { speaking: { value: '  ', ts: 40 } } },
    e: { id: 'e', state: {} },
  };
  assert.deepEqual(lastSpoken(devices), { id: 'b', message: 'À table !', ts: 20 });
  assert.deepEqual(lastSpoken(devices, 15), { id: 'b', message: 'À table !', ts: 20 });
  assert.equal(lastSpoken(devices, 20), null);
  assert.equal(lastSpoken(null), null);
});

test('« moli » : the photos Moli serves itself', () => {
  assert.equal(photoSource('moli'), '/api/affichage');
  assert.equal(photoSource(' moli '), '/api/affichage');
  assert.equal(photoSource('https://example.com'), '');
});
