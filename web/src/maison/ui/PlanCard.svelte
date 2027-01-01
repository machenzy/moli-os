<script>
  import { onMount } from 'svelte';
  import Icon from './Icon.svelte';
  import { hub, home, isGroup } from '../lib/home.svelte.js';
  import Drawing from '../plan/Drawing.svelte';
  import Model from '../plan/Model.svelte';
  import { SKINS } from '../plan/skins.js';
  import { inFixtures, iconOf, alarming, opening, lit } from '../plan/token.js';
  import { t } from '../../lib/i18n.svelte.js';

  /** The house's plan on a display (`#/affichage/<name>`): the « Épuré » model
   *  of its first drawn floor, one layer, one point of view, nothing to touch. */
  let { layer = 'essentiel', view = '3d' } = $props();

  /** A plan arranged from another screen reaches this one without a reload. */
  const EVERY = 10 * 60_000;
  let floor = $state.raw(null);
  let drawn = '';
  let rev = $state(0);
  let missing = $state(false);
  /** No WebGL here: the flat drawing. */
  let flat = $state(false);

  async function load() {
    try {
      const res = await fetch('/api/plan');
      if (!res.ok) return;
      const next = (await res.json()).floors?.find((f) => f.size) ?? null;
      missing = !next;
      const text = JSON.stringify(next);
      if (text === drawn) return;
      drawn = text;
      floor = next;
      rev += 1;
    } catch {
      /* keep the plan known */
    }
  }
  onMount(() => {
    load();
    const timer = setInterval(() => (floor || missing ? null : load()), 15_000);
    const slow = setInterval(load, EVERY);
    return () => {
      clearInterval(timer);
      clearInterval(slow);
    };
  });

  const inFixture = $derived(inFixtures(hub.devices));
  const pinnable = (d) => !isGroup(d) && !inFixture.has(d.id);
</script>

{#snippet token(_spot, d)}
  <span class="token" class:lit={lit(d)} class:alarm={alarming(d)} class:open={opening(d)} class:off={d.online === false}>
    <Icon name={iconOf(d)} size={16} />
  </span>
{/snippet}

<section class="card plan-card">
  <div class="card-head">
    <h2><Icon name="home-roof" size={18} />{t('maison.plan.titre')}</h2>
    {#if layer !== 'essentiel'}<span class="what">{t(`maison.vivant.calque.${layer}`)}</span>{/if}
  </div>
  <div class="picture">
    {#if floor && flat}
      <Drawing {floor} skin={SKINS.epure} keep={pinnable} fill {token} />
    {:else if floor}
      {#key `${rev}:${layer}:${view}`}
        <Model {floor} {pinnable} fixed={{ layer, view }} night={home.side === 'night'} {token} onfail={() => (flat = true)} />
      {/key}
    {:else if missing}
      <p>{t('maison.plan.vide_titre')}</p>
    {/if}
  </div>
</section>

<style>
  .plan-card {
    display: flex;
    flex-direction: column;
    min-height: 320px;
  }

  .plan-card .card-head {
    margin-bottom: 6px;
  }

  .what {
    color: var(--ink-3);
    font-size: 13px;
  }

  .picture {
    position: relative;
    flex: 1;
    min-height: 0;
  }

  .picture > :global(*) {
    position: absolute;
    inset: 0;
  }

  .picture p {
    display: grid;
    place-items: center;
    margin: 0;
    color: var(--ink-3);
  }

  .token {
    display: grid;
    place-items: center;
    border-radius: 50%;
    background: var(--surface);
    color: var(--ink-2);
    box-shadow: var(--shadow-lift);
  }

  .token.lit {
    background: var(--warm);
    color: #1c1407;
  }

  .token.open {
    background: var(--cool-soft);
    color: var(--cool);
  }

  .token.alarm {
    background: var(--alert);
    color: var(--on-alert);
  }

  .token.off {
    opacity: 0.45;
  }
</style>
