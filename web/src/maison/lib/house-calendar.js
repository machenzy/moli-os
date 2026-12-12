// The house's own calendar (`managed`) seen from the calendar page: which
// one it is, which of its events a tapped one is, which calendars a person
// may replace by a file. Read from `/api/calendars`; pure functions,
// tested in house-calendar.test.js.

/** The house's own calendar (the one a person writes in), or null. */
export const houseOf = (data) => (data?.calendars ?? []).find((c) => c.managed) ?? null;

/** The calendars a person may replace by an `.ics` file: the declared
 *  files, not the online ones (those are read from their address). */
export const replaceable = (data) => (data?.calendars ?? []).filter((c) => !c.online);

const sameName = (name) => String(name ?? '').trim().replace(/\s+/g, ' ').toLowerCase();

/** The house calendar's event behind an event of the page (`/api/agenda`
 *  gives no `uid`): same calendar, same first day, same name. With its
 *  `uid`, `first`, `last`, `quiet` and `instance`; null when it is not one. */
export function houseEntry(data, event) {
  const house = houseOf(data);
  if (!house || !event) return null;
  const calendars = event.calendars ?? [`${event.instance}:${event.calendar}`];
  if (!calendars.includes(`${house.instance}:${house.id}`)) return null;
  const first = String(event.start ?? '').slice(0, 10);
  const found = (house.events ?? []).find((e) => e.uid && e.first === first && sameName(e.name) === sameName(event.name));
  return found ? { ...found, quiet: !!found.quiet, instance: house.instance, calendar: house.name } : null;
}
