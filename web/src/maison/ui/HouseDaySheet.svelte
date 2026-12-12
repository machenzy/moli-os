<script>
  import { untrack } from 'svelte';
  import { t } from '../../lib/i18n.svelte.js';
  import { home } from '../lib/home.svelte.js';
  import Icon from './Icon.svelte';

  /** A day of the house's own calendar (`managed`), from the calendar page:
   *  added, changed or removed (congés, invités, jours calmes). And, for a
   *  new one, a declared calendar replaced by an `.ics` file. Each change
   *  asks for a person (the house's code when the screen has none).
   *  `house`: the house's calendar (`{instance, name}`); `entry`: its event
   *  to change (`{uid, name, first, last, quiet}`, none: a new one);
   *  `day`, `name`: a new one's first values; `files`: the calendars a file
   *  may replace; `ondone(message)` once changed; `onclose`. */
  let { house, entry = null, day = '', name = '', files = [], ondone, onclose } = $props();

  let draft = $state(untrack(() => (entry ? { name: entry.name, first: entry.first, last: entry.last, quiet: !!entry.quiet } : { name, first: day, last: day, quiet: false })));
  let busy = $state(false);
  let message = $state('');
  let picker = $state(null);
  let target = $state(null);

  const base = $derived(`/api/calendars/${encodeURIComponent(house.instance)}`);

  /** A change asked of Moli; the house's code first when it wants one. */
  async function ask(url, init, done, again) {
    busy = true;
    message = '';
    try {
      const res = await fetch(url, init);
      if (res.status === 403) {
        home.held = { label: t('calendrier.maison.titre', { nom: house.name }), reason: 'ton code', custom: again };
        return;
      }
      const body = res.status === 204 ? {} : await res.json().catch(() => ({}));
      if (!res.ok) throw new Error(body.error ?? res.statusText);
      ondone?.(done(body));
      onclose();
    } catch (e) {
      message = t('systeme.calendrier.refuse', { erreur: e.message });
    } finally {
      busy = false;
    }
  }

  function save() {
    if (!draft.name.trim() || !draft.first) {
      message = t('systeme.calendrier.nom_evenement');
      return;
    }
    const body = JSON.stringify({ name: draft.name.trim(), first: draft.first, last: draft.last && draft.last >= draft.first ? draft.last : draft.first, quiet: draft.quiet });
    const headers = { 'Content-Type': 'application/json' };
    if (entry) {
      ask(`${base}/events/${encodeURIComponent(entry.uid)}`, { method: 'PUT', headers, body }, () => t('systeme.calendrier.modifie', { nom: draft.name.trim() }), save);
    } else {
      ask(`${base}/events`, { method: 'POST', headers, body }, () => t('systeme.calendrier.ajoute', { nom: draft.name.trim() }), save);
    }
  }

  function remove() {
    if (!confirm(t('systeme.calendrier.retirer_question', { nom: entry.name }))) return;
    const again = () => ask(`${base}/events/${encodeURIComponent(entry.uid)}`, { method: 'DELETE' }, () => t('systeme.calendrier.retire', { nom: entry.name }), again);
    again();
  }

  function choose(calendar) {
    target = calendar;
    picker.click();
  }

  async function replace() {
    const file = picker.files?.[0];
    picker.value = '';
    const calendar = target;
    if (!file || !calendar) return;
    if (!confirm(t('systeme.calendrier.remplacer_question', { nom: calendar.name, fichier: file.name }))) return;
    const bytes = await file.arrayBuffer();
    const again = () =>
      ask(
        `/api/calendars/${encodeURIComponent(calendar.instance)}/${encodeURIComponent(calendar.id)}`,
        { method: 'PUT', headers: { 'Content-Type': 'text/calendar' }, body: bytes },
        (read) => t('systeme.calendrier.remplace', { nom: calendar.name, n: read.events ?? 0 }),
        again,
      );
    again();
  }
</script>

{#if !home.held}
  <button class="scrim" aria-label={t('calendrier.fermer')} onclick={onclose}></button>
{/if}
<div class:hidden={!!home.held} class="sheet" role="dialog" aria-modal="true" aria-labelledby="house-day">
  <input bind:this={picker} type="file" accept=".ics,text/calendar" hidden onchange={replace} />
  <h2 id="house-day"><Icon name="calendar-house" size={26} />{t('calendrier.maison.titre', { nom: house.name })}</h2>
  <p class="hint">{t('systeme.calendrier.maison_role', { nom: house.name })}</p>

  <input class="inline title" bind:value={draft.name} maxlength="80" placeholder={t('systeme.calendrier.nom_evenement')} aria-label={t('systeme.calendrier.nom_evenement')} />
  <div class="row">
    <Icon name="calendar" size={20} />
    <label>{t('systeme.calendrier.du')} <input class="inline" type="date" bind:value={draft.first} required /></label>
    <label>{t('systeme.calendrier.au')} <input class="inline" type="date" bind:value={draft.last} min={draft.first} /></label>
  </div>
  <div class="row">
    <Icon name="moon" size={20} />
    <button class="pill" class:on={draft.quiet} aria-pressed={draft.quiet} onclick={() => (draft.quiet = !draft.quiet)}>{t('systeme.calendrier.jour_calme')}</button>
  </div>

  <div class="actions">
    {#if entry}<button class="ghost danger" disabled={busy} onclick={remove}><Icon name="trash" size={18} />{t('systeme.calendrier.supprimer')}</button>{/if}
    <button class="ghost" onclick={onclose}>{t('systeme.calendrier.annuler')}</button>
    <button class="primary" disabled={busy} onclick={save}>{entry ? t('systeme.calendrier.enregistrer') : t('systeme.calendrier.ajouter', { nom: house.name })}</button>
  </div>

  {#if !entry && files.length}
    <div class="files">
      <span class="hint">{t('calendrier.maison.fichier')}</span>
      {#each files as c (`${c.instance}:${c.id}`)}
        <button class="ghost" disabled={busy} onclick={() => choose(c)}><Icon name="download" size={18} />{c.name}</button>
      {/each}
    </div>
  {/if}
  {#if message}<p class="error" role="alert">{message}</p>{/if}
</div>

<style>
  .hidden {
    display: none !important;
  }

  .scrim {
    position: fixed;
    inset: 0;
    z-index: 50;
    border: 0;
    background: rgb(0 0 0 / 35%);
  }

  .sheet {
    position: fixed;
    left: 50%;
    top: 50%;
    transform: translate(-50%, -50%);
    z-index: 51;
    width: min(620px, calc(100vw - 32px));
    max-height: calc(100dvh - 40px);
    overflow-y: auto;
    display: grid;
    gap: 14px;
    padding: 26px 28px 22px;
    border-radius: var(--r-xl, 24px);
    background: var(--surface);
    box-shadow: var(--shadow-lift);
  }

  h2 {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 0;
    font-size: 22px;
  }

  .hint {
    margin: 0;
    color: var(--ink-3);
  }

  .inline {
    min-width: 0;
    padding: 6px 8px;
    border: 0;
    border-bottom: 2px solid var(--line);
    border-radius: 6px 6px 0 0;
    background: transparent;
    color: var(--ink);
    font: inherit;
    font-size: 18px;
  }

  .inline:focus {
    outline: none;
    border-bottom-color: var(--ink);
  }

  .inline.title {
    font-size: 28px;
    font-weight: 780;
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
    color: var(--ink-2);
  }

  .row label {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .pill,
  .ghost,
  .primary {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    min-height: 46px;
    padding: 0 18px;
    border: 0;
    border-radius: 999px;
    background: var(--surface-2, var(--surface));
    color: var(--ink);
    font: inherit;
    font-weight: 650;
    cursor: pointer;
  }

  .pill {
    background: transparent;
    box-shadow: inset 0 0 0 2px var(--line);
  }

  .pill.on,
  .primary {
    background: var(--ink);
    color: var(--surface);
  }

  .primary:disabled,
  .ghost:disabled {
    opacity: 0.5;
  }

  .danger {
    color: var(--alert);
    margin-right: auto;
  }

  .actions,
  .files {
    display: flex;
    justify-content: flex-end;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }

  .files {
    justify-content: flex-start;
    padding-top: 12px;
    border-top: 1px solid var(--line);
  }

  .files .hint {
    flex-basis: 100%;
  }

  .error {
    margin: 0;
    color: var(--alert);
  }
</style>
