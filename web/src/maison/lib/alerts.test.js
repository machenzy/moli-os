import { test } from 'node:test';
import assert from 'node:assert/strict';
import { alertNotices, alertRules, batteryBelow } from './alerts.js';

const state = {
  'z2m:porte': { contact: false },
  'z2m:baie': { contact: true },
  'z2m:loin': { contact: false },
  'maison:canicule': { on: true },
  'maison:volet_a': { on: true },
  'maison:volet_b': { on: false },
  'maison:volet_c': { on: true },
  'maison:seuil': { value: 23.5 },
  'z2m:cuisine': { temperature: 24.1 },
  'z2m:salle': { temperature: 20.8 },
  'z2m:ficus': { soil_moisture: 30, soil_warning: 40 },
  'valetudo:robot': { fault: true, detail: 'Roue bloquée' },
};
const read = {
  value: (id, k) => state[id]?.[k] ?? null,
  online: (id) => (id === 'z2m:loin' ? false : true),
  name: (id) => `nom ${id}`,
  ids: () => Object.keys(state),
};

test('rules that cannot hold are dropped, the rest get defaults', () => {
  const rules = alertRules({
    alerts: [
      { id: 'a', point: 'on', is: true },
      { id: 'a', point: 'on' },
      { id: 'a', point: 'on', is: true, above: 2 },
      { id: [], point: 'on', is: true },
      { id: 'a', point: 'x', above: 'pas une référence' },
      { id: 'a', is: true },
      { id: 'a', point: 'on', is: true, tone: 'rouge', href: 'https://x', group: true },
      null,
    ],
  });
  assert.equal(rules.length, 2);
  assert.deepEqual(rules[0], { ids: [{ id: 'a', name: null }], point: 'on', op: 'is', limit: true, group: false, text: '{name}', icon: 'alert', tone: 'warm', href: undefined });
  assert.equal(rules[1].tone, 'warm');
  assert.equal(rules[1].href, undefined);
  assert.equal(rules[1].text, '{names}');
  assert.deepEqual(alertRules({}), []);
  assert.deepEqual(alertRules({ alerts: 'x' }), []);
});

test('an open door, a helper, a threshold read from a helper or the sensor itself', () => {
  const rules = alertRules({
    alerts: [
      { id: ['z2m:porte', 'z2m:baie', { id: 'z2m:loin', name: 'Loin' }], point: 'contact', is: false, text: '{name} ouverte', icon: 'door-open' },
      { id: 'maison:canicule', point: 'on', is: true, text: 'Mode canicule actif', tone: 'alert', href: '#/pieces' },
      { id: [{ id: 'z2m:cuisine', name: 'Cuisine' }, { id: 'z2m:salle', name: 'Salle' }], point: 'temperature', above: 'maison:seuil/value', text: 'Chaud en {name} : {value} °C' },
      { id: { id: 'z2m:ficus', name: 'Ficus' }, point: 'soil_moisture', below: 'z2m:ficus/soil_warning', text: '{name} à arroser ({value} %)' },
      { id: 'z2m:salle', point: 'temperature', below: 10, text: 'jamais' },
      { id: 'inconnu', point: 'on', is: true, text: 'jamais' },
    ],
  });
  assert.deepEqual(
    alertNotices(rules, read).map((n) => n.text),
    ['nom z2m:porte ouverte', 'Mode canicule actif', 'Chaud en Cuisine : 24.1 °C', 'Ficus à arroser (30 %)'],
  );
  const canicule = alertNotices(rules, read)[1];
  assert.deepEqual(canicule, { tone: 'alert', icon: 'alert', href: '#/pieces', text: 'Mode canicule actif' });
  assert.equal(alertNotices(rules, read, (v) => String(v).replace('.', ','))[2].text, 'Chaud en Cuisine : 24,1 °C');
});

test('a group says one line, and « * » looks at every device', () => {
  const rules = alertRules({
    alerts: [
      { id: [{ id: 'maison:volet_a', name: 'Cuisine' }, 'maison:volet_b', { id: 'maison:volet_c', name: 'Salle' }], point: 'on', is: true, group: true, text: '{count} volets fermés auto : {names}' },
      { id: '*', point: 'contact', is: false, group: true, text: 'Ouvert : {names} {inconnu}' },
    ],
  });
  assert.deepEqual(alertNotices(rules, read).map((n) => n.text), ['2 volets fermés auto : Cuisine, Salle', 'Ouvert : nom z2m:porte {inconnu}']);
});

test('the battery warning level', () => {
  assert.equal(batteryBelow([], 22, 25), true);
  assert.equal(batteryBelow([], 25, 25), false);
  assert.equal(batteryBelow([], 22, undefined), false);
  assert.equal(batteryBelow([], null, 25), false);
  assert.equal(batteryBelow([{ key: 'charging' }], 10, 25), false);
});

test('a notice reads another point of its device by its key', () => {
  const rules = alertRules({ alerts: [{ id: { id: 'valetudo:robot', name: 'Robot' }, point: 'fault', is: true, text: '{name} : {detail} {inconnu}' }] });
  assert.deepEqual(alertNotices(rules, read).map((n) => n.text), ['Robot : Roue bloquée {inconnu}']);
});
