<script>
  import { home, hub, readPref, nameOf } from '../lib/home.svelte.js';
  import { accueilCard } from '../lib/accueil-cards.js';
  import { displayName, displayNames, displayOf, lastSpoken, SLIDE_SIZES, zoomFor } from '../lib/affichage.js';
  import { t, locale } from '../../lib/i18n.svelte.js';
  import Accueil from './Accueil.svelte';
  import Diaporama from '../ui/Diaporama.svelte';

  /** Shyrka : un affichage (home.json `displays.<name>`, lib/affichage.js),
   *  pour un écran que personne ne touche : la télé en veille, une tablette
   *  murale. Le diaporama à gauche quand il est activé ; à droite l'en-tête
   *  de l'Accueil, ses alertes, les cartes choisies, puis les annonces.
   *  Lecture seule : rien ne s'y clique (`inert`), aucune commande ne part. */
  let { name = '' } = $props();

  const wide = (id) => !!accueilCard(id)?.wide;
  const shown = $derived(name && !displayName(name) ? null : displayOf(home.config, name, wide));
  const sizes = $derived(shown ? Object.fromEntries(shown.cards.map((c) => [c.id, c.size])) : null);
  const plan = $derived(shown?.cards.find((c) => c.id === 'plan'));
  const slides = $derived(shown?.slideshow);
  const source = $derived(slides?.source || readPref('maison-photos', ''));

  // Moli's last word to the whole house, for ten minutes (as on the wall):
  // a notice, or a sentence a speaker says aloud (its `speaking` point).
  let said = $state(null);
  $effect(() => {
    const n = hub.notices.find((x) => x.to == null && typeof x.message === 'string');
    if (n && n.ts > (said?.ts ?? 0)) said = n;
  });
  $effect(() => {
    const spoken = lastSpoken(hub.devices, said?.ts ?? 0);
    if (spoken) said = { ...spoken, title: t('maison.affichage.annonce_sur', { name: nameOf(spoken.id) }) };
  });
  const fresh = $derived(said && home.now - said.ts < 10 * 60_000 ? said : null);
  let width = $state(typeof window === 'undefined' ? 1920 : window.innerWidth);
  const zoom = $derived(shown ? zoomFor(shown.scale, width) : 1);
  const hm = (ts) => new Date(ts).toLocaleTimeString(locale(), { hour: '2-digit', minute: '2-digit' });
</script>

<svelte:window bind:innerWidth={width} />

{#if home.config}
  <div
    class="affichage"
    class:no-date={shown && !shown.header.date}
    class:no-greeting={shown && !shown.header.greeting}
    class:no-clock={shown && !shown.header.clock}
    class:no-alerts={shown && !shown.alerts}
    inert
  >
    {#if !shown}
      <div class="missing">
        <h1>{t('maison.affichage.introuvable', { name: name || '—' })}</h1>
        <p>{t('maison.affichage.aide')}</p>
        {#if displayNames(home.config).length}
          <p>{t('maison.affichage.connus', { names: displayNames(home.config).join(', ') })}</p>
        {/if}
      </div>
    {:else}
      {#if slides.enabled}
        <div class="left" style:width="{SLIDE_SIZES[slides.size]}%">
          <Diaporama {source} mode={slides.mode} seconds={slides.seconds} shuffle={slides.shuffle} title={slides.title} />
        </div>
      {/if}
      <div class="right" style:zoom={zoom === 1 ? null : zoom}>
        <div class="house">
          <Accueil only={shown.cards.map((c) => c.id)} {sizes} {plan} />
        </div>
        {#if shown.announcements}
          <section class="announce" aria-live="polite">
            <div class="label"><i></i><strong>{t('maison.tableau.moli_dit')}</strong><span>{fresh ? hm(fresh.ts) : t('maison.tableau.en_direct_court')}</span></div>
            <h2>{fresh ? fresh.title || t('maison.tableau.message') : t('maison.tableau.calme')}</h2>
            <p>{fresh ? fresh.message : t('maison.tableau.calme_detail')}</p>
          </section>
        {/if}
      </div>
    {/if}
  </div>
{/if}

<style>
  /* The whole screen, over the menu (as the wall's page). */
  .affichage {
    position: fixed;
    inset: 0;
    z-index: 200;
    display: flex;
    overflow: hidden;
    background: var(--bg);
    color: var(--ink);
    cursor: none;
  }

  .left {
    flex: none;
    height: 100%;
  }

  .right {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 18px;
    padding: 26px 28px;
  }

  .house {
    flex: 1;
    min-height: 0;
    overflow: hidden;
  }

  /* The Accueil's header as one bar: the greeting and the date, the time on the right. */
  .house :global(.hello) {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    grid-template-areas: 'hello time' 'date time';
    align-items: center;
    column-gap: 24px;
    padding: 18px 24px;
    border-radius: var(--r-lg);
    background: var(--surface);
    box-shadow: var(--shadow);
  }
  .house :global(.hello h1) {
    grid-area: hello;
    font-size: 34px;
  }
  .house :global(.hello .date) {
    grid-area: date;
    text-transform: capitalize;
  }
  .house :global(.hello .time) {
    grid-area: time;
    font-size: 56px;
    font-weight: 300;
    color: var(--ink);
    letter-spacing: -0.02em;
  }
  .no-greeting .house :global(.hello) {
    grid-template-areas: 'date time';
  }
  .no-date .house :global(.hello) {
    grid-template-areas: 'hello time';
  }
  .no-date .house :global(.hello .date),
  .no-greeting .house :global(.hello h1),
  .no-clock .house :global(.hello .time),
  .no-alerts .house :global(.notices) {
    display: none;
  }
  /* The alarm's panel is a control: not on a display (its alerts stay in the chips). */
  .house :global(.alarm-card) {
    display: none;
  }
  .no-date.no-greeting.no-clock .house :global(.hello) {
    display: none;
  }

  /* The cards: two columns, each card the room the display gives it. */
  .house :global(.grid.only) {
    grid-template-columns: repeat(2, minmax(0, 1fr));
    grid-auto-flow: dense;
  }
  .house :global(.grid .block[data-size='small']),
  .house :global(.grid .block[data-size='tall']) {
    grid-column: auto;
  }
  .house :global(.grid .block[data-size='wide']),
  .house :global(.grid .block[data-size='large']) {
    grid-column: 1 / -1;
  }
  .house :global(.grid .block[data-size='tall']),
  .house :global(.grid .block[data-size='large']) {
    grid-row: span 2;
  }

  /* The cards take the height that is left, never more: a row gives way
     (the house's header, alerts and announcements stay whole), and a
     camera shows its whole picture in the room its row is given. */
  .house :global(.accueil) {
    height: 100%;
    grid-template-rows: auto auto minmax(0, 1fr);
  }
  .house :global(.grid.only) {
    min-height: 0;
    grid-auto-rows: minmax(0, auto);
    align-items: stretch;
  }
  .house :global(.grid.only .block) {
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .house :global(.grid.only .block > *) {
    flex: 1;
    min-height: 0;
  }
  .house :global(.grid.only .custom) {
    display: flex;
    flex-direction: column;
  }
  .house :global(.grid.only .custom .row:has(.cam)) {
    flex: 1;
    min-height: 0;
  }
  /* The picture asks for no height of its own: its row's other cards set it. */
  .house :global(.grid.only .custom .cam) {
    position: relative;
    height: 100%;
    min-height: 160px;
  }
  .house :global(.grid.only .custom figure.cam) {
    position: absolute;
    inset: 0;
    min-height: 0;
  }
  .house :global(.grid.only .custom .frame) {
    height: 100%;
    aspect-ratio: auto;
  }
  .house :global(.grid.only .custom .frame img) {
    object-fit: contain;
  }

  /* The plan too: whatever room its row gives it. */
  .house :global(.grid.only .plan-card) {
    min-height: 300px;
  }

  .announce {
    flex: none;
    padding: 18px 22px;
    border-radius: var(--r-lg);
    background: var(--surface);
    box-shadow: var(--shadow);
  }
  .announce .label {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 14px;
    color: var(--cool);
  }
  .announce .label i {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: currentColor;
  }
  .announce .label span {
    margin-left: auto;
    color: var(--ink-3);
  }
  .announce h2 {
    margin: 8px 0 4px;
    font-size: 22px;
  }
  .announce p {
    color: var(--ink-2);
  }

  .missing {
    margin: auto;
    max-width: 40em;
    padding: 40px;
    text-align: center;
    display: grid;
    gap: 14px;
  }
  .missing p {
    color: var(--ink-2);
  }
</style>
