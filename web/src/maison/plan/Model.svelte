<script>
  import { onMount } from 'svelte';
  import Icon from '../ui/Icon.svelte';
  import { hub, home, value, deviceKind, isOn, isPlant, roomOf, num, relative, doorOpen, leak, lowBattery, plantNeeds, coverPosition, protectedRoom, savePref, readPref } from '../lib/home.svelte.js';
  import { t } from '../../lib/i18n.svelte.js';
  import { OUTSIDE } from '../lib/outside.js';
  import { bbox, inside, labelAt, area } from './geometry.js';
  import { LAYERS, SCALE, byRoom, doorsOf, climateOf, declutter, heat, isOutdoor, openingLinks, shownRooms, shows, speaks } from './vivant.js';
  import { MODEL } from './skins.js';

  /**
   * The house as a model that says one thing at a time: temperatures, lights,
   * openings, the essential, or everything. One scene, seen from above or in
   * 3D; the rooms' names and the devices are HTML laid over it.
   * `fixed` ({ layer, view }): on a display, the picture alone, which fills its
   * box; neither the controls nor this screen's own last choice. Only what is
   * lit, open or wrong has a token, and « Essentiel » says the temperatures too.
   */
  let { floor, night = false, pinnable = () => true, token, ontap = () => {}, onfail = () => {}, fixed = null } = $props();

  let host = $state(null);
  let scene = $state(null);
  // svelte-ignore state_referenced_locally
  let view = $state((fixed?.view ?? readPref('plan-vue', '3d')) === 'top' ? 'top' : '3d');
  // svelte-ignore state_referenced_locally
  const kept = fixed?.layer ?? readPref('plan-calque', LAYERS[0].id);
  let layer = $state(LAYERS.some((l) => l.id === kept) ? kept : LAYERS[0].id);
  let looked = $state(null);

  const palette = $derived(night ? MODEL.night : MODEL.day);
  const rooms = $derived(shownRooms(floor));

  // ---- what each room says -----------------------------------------------------------

  const inRoom = $derived(byRoom(floor, hub.devices, roomOf));
  /** Neither a pot nor a forecast is the room's air. */
  const elsewhere = (d) => isPlant(d) || d.id === OUTSIDE || d.id === home.config?.outdoor?.weather;

  const contact = (d) => d.points.some((p) => p.key === 'contact' || p.key === 'doorcontact_state');

  const said = $derived(
    new Map(
      rooms.map((r) => {
        const list = inRoom.get(r.id) ?? [];
        const doors = doorsOf(r, list, hub.devices, contact, roomOf);
        const lights = list.filter((d) => pinnable(d) && ['light', 'group'].includes(deviceKind(d)));
        return [
          r.id,
          {
            climate: climateOf(list, home.now, elsewhere),
            lights: lights.length,
            lit: lights.filter((d) => isOn(d.id)).length,
            doors: doors.length,
            open: doors.filter((d) => doorOpen(d.id) === true).length,
            locked: Boolean(r.room && protectedRoom(r.room)),
          },
        ];
      }),
    ),
  );

  const smoke = (id) => value(id, 'smoke') === true || leak(id);
  const abnormal = (d) =>
    smoke(d.id) || doorOpen(d.id) === true || d.online === false || lowBattery(d.id) || (isPlant(d) && plantNeeds(d).thirsty);

  const pins = $derived(
    (floor.devices ?? [])
      .map((spot) => ({ spot, d: hub.devices[spot.id] }))
      .filter(({ d }) => d && pinnable(d) && shows(layer, { kind: deviceKind(d), contact: contact(d), abnormal: abnormal(d) }))
      .filter(({ d }) => !fixed || speaks(layer, { kind: deviceKind(d), lit: isOn(d.id), open: doorOpen(d.id) === true, alarm: smoke(d.id), thirsty: isPlant(d) && plantNeeds(d).thirsty, online: d.online, power: value(d.id, 'power') })),
  );

  const links = $derived(
    openingLinks(floor, (id) => {
      const d = hub.devices[id];
      if (!d) return null;
      return deviceKind(d) === 'cover' ? 'cover' : contact(d) ? 'contact' : null;
    }),
  );

  // Drawn again only when it would look different: a clock's tick is not a
  // reason (a screen left on all day).
  let painted = '';
  $effect(() => {
    if (!scene) return;
    const tints = new Map(
      rooms.map((r) => {
        const s = said.get(r.id);
        if (layer === 'temperature') {
          if (isOutdoor(r)) return [r.id, {}];
          if (!s.climate) return [r.id, { hatch: 'none' }];
          return [r.id, s.climate.stale ? { hatch: 'stale' } : { color: heat(s.climate.t, palette.heat) }];
        }
        return [r.id, layer !== 'ouvertures' && !isOutdoor(r) && s.lit ? { color: palette.lit } : {}];
      }),
    );
    const openings = links.map((l) => {
      const position = l.cover && (fixed || layer === 'ouvertures') ? coverPosition(l.cover) : null;
      return { open: Boolean(l.contact && doorOpen(l.contact) === true), closed: position == null ? 0 : 1 - position / 100 };
    });
    const key = JSON.stringify([palette, accent, [...tints], openings]);
    if (key === painted) return;
    painted = key;
    scene.paint({ palette: { ...palette, accent }, rooms: tints, openings });
  });

  /** The house's own accent, whatever its theme. */
  let accent = $state('#4b74f2');
  $effect(() => {
    void night;
    void home.config;
    const c = host && getComputedStyle(host).getPropertyValue('--cool').trim();
    if (/^#[0-9a-f]{6}$/i.test(c)) accent = c;
  });

  // ---- laid over the model -----------------------------------------------------------

  const labels = new Map(); // room id → element
  const tokens = new Map(); // device id → element
  const keepIn = (map, id) => (el) => {
    map.set(id, el);
    return () => map.delete(id);
  };

  /** On a display nobody comes closer to read a name left out: every place of
   *  the room is tried, the nearest to its middle first. */
  const STEPS = [-0.4, -0.3, -0.2, -0.1, 0, 0.1, 0.2, 0.3, 0.4];
  const CLOSE = STEPS.flatMap((x) => STEPS.map((y) => [x, y])).sort((a, b) => Math.hypot(...a) - Math.hypot(...b));
  /** Where a room's name may go: its middle, then lower, higher, aside. */
  const spots = $derived(
    new Map(
      rooms.map((r) => {
        const b = bbox(r.poly);
        const c = labelAt(r.poly);
        const near = [[0, 0], [0, 0.22], [0, -0.22], [0.2, 0], [-0.2, 0], [0.2, 0.22], [-0.2, 0.22], [0.2, -0.22], [-0.2, -0.22], [0, 0.36], [0, -0.36]];
        return [r.id, (fixed ? CLOSE : near).map(([dx, dy]) => [c[0] + dx * b.w, c[1] + dy * b.h]).filter(([x, y]) => inside(r.poly, x, y))];
      }),
    ),
  );
  /** Which name wins a place: the room looked at, those that say something, the largest
   *  (on a display the smallest: the others have room to step aside). */
  const order = $derived(
    [...rooms].sort((a, b) => {
      const weight = (r) => (r.id === looked ? 1e6 : 0) + (said.get(r.id)?.climate ? 1000 : 0) + (isOutdoor(r) ? -500 : 0) + (fixed ? -area(r.poly) / 1e6 : area(r.poly));
      return weight(b) - weight(a);
    }),
  );

  function lay() {
    if (!scene) return;
    const taken = [];
    const half = fixed ? 13 : 16; // a token's, as drawn below
    for (const { spot } of pins) {
      const el = tokens.get(spot.id);
      const p = scene.project(spot.x, spot.y, 60);
      if (!el) continue;
      el.style.visibility = p ? '' : 'hidden';
      if (!p) continue;
      el.style.transform = `translate(${p[0].toFixed(1)}px, ${p[1].toFixed(1)}px)`;
      taken.push({ x: p[0] - half, y: p[1] - half, w: 2 * half, h: 2 * half });
    }
    // A name stays whole in the picture.
    const W = host.clientWidth;
    const within = (w) => ([x, y]) => [Math.min(W - w / 2 - 2, Math.max(w / 2 + 2, x)), y];
    const items = order
      .map((r) => {
        const el = labels.get(r.id);
        return el && { id: r.id, w: el.offsetWidth, h: el.offsetHeight, spots: spots.get(r.id).map(([x, y]) => scene.project(x, y)).filter(Boolean).map(within(el.offsetWidth)) };
      })
      .filter(Boolean);
    const at = declutter(items, taken);
    for (const [id, el] of labels) {
      const p = at.get(id);
      el.classList.toggle('away', !p);
      if (p) el.style.transform = `translate(${p[0].toFixed(1)}px, ${p[1].toFixed(1)}px) translate(-50%, -50%)`;
    }
  }

  // What is said changed: the names take their places again.
  $effect(() => {
    void [pins, said, layer, order, spots];
    requestAnimationFrame(lay);
  });

  onMount(() => {
    let gone = false;
    let mounted = null;
    import('./model3d.js')
      .then(({ mount }) => {
        if (gone) return;
        mounted = mount(host, {
          floor: $state.snapshot(floor),
          view,
          onroom: (id) => {
            ontap();
            look(id === looked ? null : id);
          },
          onframe: lay,
        });
        scene = mounted;
      })
      // No WebGL here: the page draws the flat plan instead.
      .catch(() => !gone && onfail());
    return () => {
      gone = true;
      mounted?.dispose();
    };
  });

  function see(v) {
    view = v;
    savePref('plan-vue', v);
    scene?.look(v);
  }

  function choose(id) {
    layer = id;
    savePref('plan-calque', id);
    ontap();
  }

  function look(id) {
    looked = id;
    scene?.focus(id);
  }

  /** The temperatures are said on their layer, and by a display's essentials. */
  const measured = $derived(layer === 'temperature' || (Boolean(fixed) && layer === 'essentiel'));
  const named = (r) => !fixed || layer !== 'essentiel' || Boolean(said.get(r.id)?.climate);
  const degrees = (c) => `${num(c.t, 1)} °C`;
  /** One line per room, for the bar. */
  function line(r) {
    const s = said.get(r.id);
    if (layer === 'lumieres') return s.lights ? (s.lit ? t('maison.vivant.allumees', { count: s.lit }) : t('maison.vivant.eteint')) : '–';
    if (layer === 'ouvertures') return s.open ? t('maison.vivant.ouvertes', { count: s.open }) : s.doors ? t('maison.vivant.ferme') : '–';
    return s.climate ? degrees(s.climate) : t('maison.vivant.pas_de_mesure');
  }
  const barRooms = $derived(rooms.filter((r) => !isOutdoor(r) || said.get(r.id).climate));
</script>

<div class="model" class:fixed={!!fixed}>
  {#if !fixed}<div class="layers" role="radiogroup" aria-label={t('maison.vivant.montrer')}>
    {#each LAYERS as l (l.id)}
      <button role="radio" aria-checked={layer === l.id} class:active={layer === l.id} onclick={() => choose(l.id)}>
        <Icon name={l.icon} size={16} />{t(`maison.vivant.calque.${l.id}`)}
      </button>
    {/each}
  </div>{/if}

  <div class="stage">
    <div class="host" bind:this={host}></div>
    {#if !scene}<p class="wait">{t('maison.plan3d.construction')}</p>{/if}
    <div class="over" class:ready={!!scene}>
      {#each rooms.filter(named) as r (r.id)}
        {@const s = said.get(r.id)}
        <div class="label" class:outside={isOutdoor(r)} class:looked={looked === r.id} class:full={measured && (!isOutdoor(r) || s.climate)} {@attach keepIn(labels, r.id)}>
          <span class="who">{r.name}{#if s.locked}<Icon name="lock" size={12} />{/if}</span>
          {#if measured}
            {#if s.climate}
              <b>{degrees(s.climate)}</b>
              {#if s.climate.stale}
                <small>{s.climate.ts ? relative(s.climate.ts, home.now) : t('maison.vivant.ancienne')}</small>
              {:else if s.climate.h != null && !fixed}
                <small><Icon name="humidity" size={12} />{num(s.climate.h)} %</small>
              {/if}
            {/if}
          {/if}
        </div>
      {/each}
      {#each pins as { spot, d } (spot.id)}
        <div class="pin" {@attach keepIn(tokens, spot.id)}><div class="body">{@render token(spot, d)}</div></div>
      {/each}
    </div>
  </div>

  {#if !fixed}<div class="foot">
    <div class="legend">
      {#if layer === 'temperature'}
        <div class="scale">
          <i style="background: linear-gradient(90deg, {palette.heat.join(', ')})"></i>
          <span>{#each SCALE as v (v)}<em>{v}°</em>{/each}</span>
        </div>
        <span class="key"><i class="hatch" style="--line:{palette.stale}; --ground:{palette.floor}"></i>{t('maison.vivant.mesure_ancienne')}</span>
        <span class="key"><i class="hatch" style="--line:{palette.hatch}; --ground:{palette.floor}"></i>{t('maison.vivant.pas_de_mesure')}</span>
      {:else if layer === 'ouvertures'}
        <span class="key"><i style="background:{palette.open}"></i>{t('maison.vivant.ouvert')}</span>
        <span class="key"><i style="background:{palette.shutter}"></i>{t('maison.vivant.volet_baisse')}</span>
        <span class="key"><i style="background:{palette.glass}"></i>{t('maison.vivant.vitrage')}</span>
      {:else}
        <span class="key"><i style="background:{palette.lit}"></i>{t('maison.vivant.piece_eclairee')}</span>
      {/if}
      <span class="key"><Icon name="lock" size={13} />{t('maison.vivant.piece_protegee')}</span>
    </div>
    <div class="views">
      <button class:active={view === '3d'} aria-pressed={view === '3d'} onclick={() => see('3d')}>3D</button>
      <button class:active={view === 'top'} aria-pressed={view === 'top'} onclick={() => see('top')}>{t('maison.vivant.dessus')}</button>
      <button aria-label={t('maison.plan.tout_le_plan')} title={t('maison.plan.tout_le_plan')} onclick={() => look(null)}><Icon name="fit" size={16} /></button>
    </div>
  </div>

  <div class="bar" role="group" aria-label={t('maison.vivant.pieces')}>
    {#each barRooms as r (r.id)}
      <button class:active={looked === r.id} aria-pressed={looked === r.id} onclick={() => look(looked === r.id ? null : r.id)}>
        <span class="who">{r.name}{#if said.get(r.id).locked}<Icon name="lock" size={12} />{/if}</span>
        <small>{line(r)}</small>
      </button>
    {/each}
  </div>{/if}
</div>

<style>
  .model {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 12px;
  }

  .stage {
    position: relative;
    height: clamp(320px, calc(100dvh - 446px), 760px);
    overflow: hidden;
  }

  .fixed {
    height: 100%;
    grid-template-rows: minmax(0, 1fr);
  }

  .fixed .stage {
    height: 100%;
  }

  .fixed .label.full:not(.outside),
  .fixed .label.full {
    gap: 0;
    padding: 3px 8px;
  }

  .fixed .label.outside:not(.full) {
    display: none;
  }

  .host,
  .over {
    position: absolute;
    inset: 0;
  }

  .over {
    pointer-events: none;
    opacity: 0;
    transition: opacity 0.4s;
  }

  .over.ready {
    opacity: 1;
  }

  .wait {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    margin: 0;
    color: var(--ink-3);
  }

  .label {
    position: absolute;
    top: 0;
    left: 0;
    display: grid;
    gap: 1px;
    color: var(--ink-2);
    font-size: 12px;
    line-height: 1.25;
    white-space: nowrap;
    transition: opacity 0.2s;
  }

  /* Read over a wall as well as over a floor. */
  .label:not(.outside) {
    padding: 1px 7px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--surface) 78%, transparent);
  }

  .label.outside {
    color: var(--ink-3);
  }

  .label.looked {
    outline: 2px solid var(--cool);
  }

  .label.full,
  .label.full:not(.outside) {
    padding: 6px 10px;
    border-radius: 11px;
    background: var(--surface);
    box-shadow: var(--shadow);
  }

  .label:global(.away) {
    opacity: 0;
  }

  .label b {
    color: var(--ink);
    font-size: 16px;
    font-variant-numeric: tabular-nums;
  }

  .who,
  small {
    display: inline-flex;
    align-items: center;
    gap: 3px;
  }

  .who {
    font-weight: 600;
  }

  small {
    color: var(--ink-3);
    font-size: 12px;
  }

  .pin {
    position: absolute;
    top: 0;
    left: 0;
    width: 0;
    height: 0;
  }

  .pin:hover,
  .pin:focus-within {
    z-index: 3;
  }

  .body {
    position: absolute;
    display: grid;
    justify-items: center;
    pointer-events: auto;
    transform: translate(-50%, -16px);
  }

  .body :global(.token) {
    width: 32px;
    height: 32px;
  }

  .fixed .body {
    transform: translate(-50%, -13px);
  }

  .fixed .body :global(.token) {
    width: 26px;
    height: 26px;
  }

  /* A device says its name when one goes to it. */
  .body :global(.name) {
    display: none;
    max-width: 160px;
  }

  .body:hover :global(.name),
  .body:focus-within :global(.name) {
    display: block;
  }

  .layers,
  .bar {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  button {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: 6px;
    padding: 8px 14px;
    border: none;
    border-radius: 999px;
    background: var(--surface);
    color: var(--ink-2);
    font: inherit;
    font-size: 13.5px;
    font-weight: 600;
    cursor: pointer;
  }

  button.active {
    background: var(--ink);
    color: var(--surface);
  }

  .foot {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 10px 16px;
  }

  .legend {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 16px;
    color: var(--ink-2);
    font-size: 12.5px;
  }

  .scale {
    width: 150px;
  }

  .scale i {
    display: block;
    height: 7px;
    border-radius: 4px;
  }

  .scale span {
    display: flex;
    justify-content: space-between;
    margin-top: 2px;
  }

  .scale em {
    font-style: normal;
    font-variant-numeric: tabular-nums;
  }

  .key {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .key i {
    width: 14px;
    height: 14px;
    border-radius: 4px;
  }

  .key .hatch {
    background: repeating-linear-gradient(135deg, var(--line) 0 1.5px, var(--ground) 1.5px 4.5px);
  }

  .views {
    display: flex;
    gap: 2px;
    margin-left: auto;
    padding: 3px;
    border-radius: 999px;
    background: var(--surface);
  }

  .views button {
    background: none;
  }

  .views button.active {
    background: var(--ink);
  }

  .bar button {
    display: grid;
    gap: 0;
    justify-items: start;
    padding: 8px 14px;
    border-radius: 14px;
  }

  .bar .active small {
    color: inherit;
  }

  @media (max-width: 760px) {
    .stage {
      height: clamp(250px, 80vw, 560px);
    }

    .label.full:not(.outside) {
      padding: 3px 7px;
    }

    .label b {
      font-size: 13px;
    }

    .label.full small {
      font-size: 10.5px;
    }
  }
</style>
