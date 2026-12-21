// The house's own alerts (home.json `alerts`): any point of any device, a
// helper included, said in the Accueil's notices (and so on every Affichage)
// while its condition holds. Silence otherwise. Docs: docs/affichage.md.
//
//   { "id": "maison:mode_canicule", "point": "on", "is": true,
//     "text": "Mode canicule actif", "icon": "sun", "tone": "warm" }
//
// `id`: a device, a list of devices (each a string or `{ id, name }` to give it
// a shorter name), or `"*"` for every device that has the point. One condition:
// `is` (equal), `above` or `below` (a number, or `"<device>/<point>"` to follow
// a helper or the sensor's own threshold). Without `group`, one line per device
// that matches, its `text` reading `{name}`, `{value}` and any other point of
// the same device by its key (`{detail}`); with `group: true`, a single line
// for all of them, reading `{names}` and `{count}`.

const TONES = new Set(['warm', 'cool', 'alert']);

/** The house's settings, cleaned: rules that cannot hold are dropped. */
export function alertRules(config) {
  const list = Array.isArray(config?.alerts) ? config.alerts : [];
  return list.flatMap((r) => {
    if (!r || typeof r !== 'object' || typeof r.point !== 'string' || !r.point) return [];
    const has = ['is', 'above', 'below'].filter((k) => r[k] !== undefined && r[k] !== null);
    if (has.length !== 1) return [];
    const ids =
      r.id === '*'
        ? '*'
        : (Array.isArray(r.id) ? r.id : [r.id]).flatMap((x) =>
            typeof x === 'string' && x ? [{ id: x, name: null }] : x && typeof x.id === 'string' && x.id ? [{ id: x.id, name: typeof x.name === 'string' && x.name ? x.name : null }] : [],
          );
    if (ids !== '*' && !ids.length) return [];
    const op = has[0];
    const limit = r[op];
    if (op !== 'is' && !Number.isFinite(limit) && !(typeof limit === 'string' && limit.includes('/'))) return [];
    return [
      {
        ids,
        point: r.point,
        op,
        limit,
        group: r.group === true,
        text: typeof r.text === 'string' && r.text ? r.text : r.group === true ? '{names}' : '{name}',
        icon: typeof r.icon === 'string' && r.icon ? r.icon : 'alert',
        tone: TONES.has(r.tone) ? r.tone : 'warm',
        href: typeof r.href === 'string' && r.href.startsWith('#/') ? r.href : undefined,
      },
    ];
  });
}

/** `"<device>/<point>"`: the device id may itself hold a `/`, the point never does. */
function followed(limit, read) {
  if (typeof limit !== 'string') return limit;
  const cut = limit.lastIndexOf('/');
  return read.value(limit.slice(0, cut), limit.slice(cut + 1));
}

const number = (v) => (typeof v === 'number' ? Math.round(v * 10) / 10 : v);
const fill = (text, values, other = () => null) =>
  text.replace(/\{(\w+)\}/g, (all, k) => {
    const v = values[k] !== undefined ? values[k] : other(k);
    return v === undefined || v === null ? all : String(v);
  });

/** Holds now? An unreachable device, or one with no report, says nothing. */
function holds(rule, id, read) {
  if (read.online(id) === false) return false;
  const v = read.value(id, rule.point);
  if (v === null || v === undefined) return false;
  if (rule.op === 'is') return v === rule.limit;
  const limit = followed(rule.limit, read);
  if (typeof v !== 'number' || typeof limit !== 'number') return false;
  return rule.op === 'above' ? v > limit : v < limit;
}

/** The notices of these rules, now. `read`: `{ value(id, point), online(id),
 *  name(id), ids() }` (every known device id, for `"*"`). */
export function alertNotices(rules, read, format = number) {
  const out = [];
  for (const rule of rules) {
    const ids = rule.ids === '*' ? read.ids().map((id) => ({ id, name: null })) : rule.ids;
    const hits = ids.filter((x) => holds(rule, x.id, read)).map((x) => ({ ...x, name: x.name ?? read.name(x.id) }));
    if (!hits.length) continue;
    const base = { tone: rule.tone, icon: rule.icon, href: rule.href };
    if (rule.group) {
      out.push({ ...base, text: fill(rule.text, { names: hits.map((h) => h.name).join(', '), count: hits.length }) });
    } else {
      for (const h of hits) {
        const values = { name: h.name, value: format(read.value(h.id, rule.point)) };
        out.push({ ...base, text: fill(rule.text, values, (k) => format(read.value(h.id, k))) });
      }
    }
  }
  return out;
}

/** home.json `battery_warning` (%): the low-battery notice speaks from this
 *  level up, not only once the sensor itself says « low » (or 15 %). A phone,
 *  or the person who carries it, is charged every day: never. */
export function batteryBelow(points, pct, warning) {
  if (!Number.isFinite(warning) || typeof pct !== 'number') return false;
  if ((points ?? []).some((p) => p.key === 'charging' || p.key === 'latitude')) return false;
  return pct < warning;
}
