<script>
  import { onMount } from 'svelte';
  import { famille, loadFamille } from '../lib/famille.svelte.js';
  import { t } from '../../lib/i18n.svelte.js';
  import Icon from '../ui/Icon.svelte';
  import Proposals from '../ui/Proposals.svelte';

  /** An event proposed in the conversation: added or refused right here, as
   *  on the calendar and family pages. Once decided, what became of it. */
  let { id } = $props();

  // The book read before this answer does not know the event yet.
  let read = $state(false);
  onMount(async () => {
    await loadFamille();
    read = true;
  });

  const waiting = $derived(famille.book?.proposals?.some((p) => p.event.id === id) ?? false);
  const added = $derived(famille.book?.events?.find((e) => e.id === id));
</script>

{#if waiting}
  <Proposals only={id} />
{:else}
  <section class="card" role="status">
    {#if !read}
      <p>…</p>
    {:else if famille.error}
      <p>{famille.error}</p>
    {:else if added}
      <p><Icon name="calendar" size={18} />{t('moli.evenement.ajoute', { nom: added.name })}</p>
      <a href="#/calendrier">{t('moli.evenement.voir')}</a>
    {:else}
      <p><Icon name="calendar" size={18} />{t('moli.evenement.absent')}</p>
    {/if}
  </section>
{/if}

<style>
  section {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 12px;
  }

  p {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0;
    font-size: 15px;
    overflow-wrap: anywhere;
  }

  a {
    display: inline-flex;
    align-items: center;
    min-height: 44px;
    padding: 0 16px;
    border-radius: 999px;
    background: var(--surface-2);
    color: var(--ink);
    font-weight: 700;
    text-decoration: none;
  }
</style>
