// What a device's token says on the plan: its icon, whether it is lit, open
// or alarming. Shared by the Plan page and the plan's card on a display.

import { value, deviceKind, isOn, isFixture, doorOpen, leak, motion, helperIcon } from '../lib/home.svelte.js';
import { sensorIcon } from './vivant.js';

const ICON = { light: 'light', group: 'light-group', plug: 'power', climate: 'air-conditioner', camera: 'cctv', speaker: 'speaker', tv: 'tv', cover: 'shutter', plant: 'sprout' };
const has = (d, key) => d.points.some((p) => p.key === key);

/** The bulbs and relays that are part of a fixture: the fixture has the pin (D12). */
export const inFixtures = (devices) => new Set(Object.values(devices).filter(isFixture).flatMap((d) => d.members ?? []));

export function iconOf(d) {
  const kind = deviceKind(d);
  if (kind === 'helper') return helperIcon(d);
  if (ICON[kind]) return ICON[kind];
  const known = sensorIcon(d, kind);
  if (has(d, 'smoke')) return 'fire';
  if (has(d, 'water_leak') || has(d, 'watersensor_state')) return 'water';
  if (has(d, 'contact') || has(d, 'doorcontact_state')) return 'door';
  if (has(d, 'occupancy') || has(d, 'motion') || has(d, 'pir')) return 'motion';
  if (has(d, 'temperature') || has(d, 'temp_current') || has(d, 'va_temperature')) return 'thermometer';
  return known ?? 'info';
}

export const alarming = (d) => value(d.id, 'smoke') === true || leak(d.id);

export const opening = (d) => doorOpen(d.id) === true || motion(d.id);

export const lit = (d) => ['light', 'group', 'plug', 'tv', 'speaker'].includes(deviceKind(d)) && isOn(d.id);
