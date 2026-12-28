<script>
  import { onMount } from 'svelte';
  import { choosePhotoLayout } from '../lib/photo-layout.js';
  import { photoOrder, photosPerRound } from '../lib/affichage.js';
  import { t } from '../../lib/i18n.svelte.js';

  /** Shyrka : le diaporama d'un affichage (lib/affichage.js). Les photos d'un
   *  service de la maison (`<source>/photos.json`, comme le mur), une à la
   *  fois (`single`) ou composées par une à trois sans recadrage (`mosaic`),
   *  en fondu, toutes les `seconds` secondes. */
  let { source = '', mode = 'mosaic', seconds = 30, shuffle = false, title = '' } = $props();

  /** Black kept all around the photos, so that none touches the edge of the
   *  screen nor the cards beside it: 10 pixels of a full-HD screen, whatever
   *  the width the browser announces (a TV may say 960). */
  const margin = () => window.innerWidth / 192;

  let width = $state(0);
  let height = $state(0);
  let stages = $state([{ frames: [], shown: false }, { frames: [], shown: false }]);
  let count = $state(null);

  const load = (src) =>
    new Promise((resolve, reject) => {
      const img = new Image();
      const deadline = setTimeout(() => reject(new Error('timeout')), 15_000);
      img.onload = () => (clearTimeout(deadline), resolve({ src, width: img.naturalWidth, height: img.naturalHeight }));
      img.onerror = () => (clearTimeout(deadline), reject(new Error('photo')));
      img.src = src;
    });

  onMount(() => {
    if (!source) return;
    let closed = false;
    let timer;
    let front = 0;
    let at = 0;
    let round = 0;
    let listed = '';
    let urls = [];
    async function show() {
      if (closed) return;
      try {
        const feed = await fetch(`${source}/photos.json`, { cache: 'no-store' }).then((r) => r.json());
        const raw = (Array.isArray(feed?.photos) ? feed.photos : []).filter((p) => typeof p === 'string');
        // A new list (or the end of a shuffled round): a new order.
        if (raw.join('\n') !== listed || (shuffle && at === 0 && round > 0)) {
          listed = raw.join('\n');
          urls = photoOrder(raw, shuffle).map((p) => (/^https?:/.test(p) ? p : source + (p.startsWith('/') ? '' : '/') + p));
          at = 0;
        }
        count = urls.length;
        if (!urls.length) {
          timer = setTimeout(show, 60_000);
          return;
        }
        const wanted = photosPerRound(mode, round, urls.length);
        const picked = Array.from({ length: wanted }, (_, i) => urls[(at + i) % urls.length]);
        const images = (await Promise.allSettled(picked.map(load))).filter((r) => r.status === 'fulfilled').map((r) => r.value);
        if (closed) return;
        if (!images.length) throw new Error('no photo');
        const m = margin();
        const layout = choosePhotoLayout(images, Math.max(width - 2 * m, 1), Math.max(height - 2 * m, 1), 12);
        // The shown composition stays until the next one is loaded.
        stages[front] = { frames: layout.frames.map((f) => ({ src: f.photo.src, x: f.x + m, y: f.y + m, w: f.w, h: f.h })), shown: true };
        stages[1 - front].shown = false;
        front = 1 - front;
        at = (at + wanted) % urls.length;
        round++;
        timer = setTimeout(show, seconds * 1000);
      } catch {
        // Nothing shown yet: say so rather than leave a black area.
        if (!urls.length) count = 0;
        if (!closed) {
          at = urls.length ? (at + 1) % urls.length : 0;
          timer = setTimeout(show, 10_000);
        }
      }
    }
    show();
    return () => {
      closed = true;
      clearTimeout(timer);
    };
  });
</script>

<section class="diaporama" aria-label={title || t('maison.affichage.diaporama')} bind:clientWidth={width} bind:clientHeight={height}>
  {#each stages as stage, i (i)}
    <div class="composition" class:visible={stage.shown}>
      {#each stage.frames as f (f.src)}
        <figure style:left="{f.x}px" style:top="{f.y}px" style:width="{f.w}px" style:height="{f.h}px"><img src={f.src} alt="" /></figure>
      {/each}
    </div>
  {/each}
  {#if !source || count === 0}
    <div class="empty">
      <svg viewBox="0 0 100 100" aria-hidden="true"><rect x="14" y="22" width="72" height="56" rx="8" /><path d="m22 70 20-22 14 14 8-8 14 16" /><circle cx="66" cy="38" r="6" /></svg>
      <p>{source ? t('maison.affichage.photos_aucune') : t('maison.affichage.photos_source')}</p>
    </div>
  {/if}
  {#if title}<div class="caption">{title}</div>{/if}
</section>

<style>
  .diaporama {
    position: relative;
    height: 100%;
    overflow: hidden;
    background: #000;
  }

  .composition {
    position: absolute;
    inset: 0;
    opacity: 0;
    transition: opacity 1.6s ease;
  }

  .composition.visible {
    opacity: 1;
  }

  figure {
    position: absolute;
    margin: 0;
    overflow: hidden;
    border-radius: 10px;
  }

  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }

  .empty {
    position: absolute;
    inset: 0;
    display: grid;
    place-content: center;
    justify-items: center;
    gap: 18px;
    padding: 40px;
    text-align: center;
    color: #8a93a6;
  }

  .empty svg {
    width: 84px;
    fill: none;
    stroke: currentColor;
    stroke-width: 4;
    stroke-linejoin: round;
  }

  .empty p {
    max-width: 28em;
    font-size: 18px;
  }

  .caption {
    position: absolute;
    left: 24px;
    bottom: 20px;
    padding: 8px 16px;
    border-radius: 999px;
    background: rgb(0 0 0 / 45%);
    color: #fff;
    font-weight: 650;
    font-size: 18px;
  }
</style>
