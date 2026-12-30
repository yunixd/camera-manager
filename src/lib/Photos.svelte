<script lang="ts">
  import { untrack } from 'svelte';
  import {
    asError,
    cancel,
    listPhotos,
    shootingInfo,
    type CommandError,
    type Photo,
    type ShootingInfo,
  } from './api';
  import { formatSize } from './format';
  import Problem from './Problem.svelte';
  import { createQueue } from './queue';
  import Thumb from './Thumb.svelte';
  import Viewer from './Viewer.svelte';

  /** Changes whenever the camera connection was used for something else. */
  let { released }: { released: number } = $props();

  let photos = $state<Photo[]>([]);
  let focused = $state<Photo | null>(null);
  let info = $state<ShootingInfo | null>(null);
  let error = $state<CommandError | null>(null);
  let message = $state('');
  let loading = $state(false);
  let stale = $state(false);
  let generation = $state(0);
  /** Position in the list of the photo being viewed */
  let viewing = $state<number | null>(null);
  let queue = $state.raw(createQueue());

  $effect(() => {
    // Run only when the connection is released, not when the list changes
    if (released > 0) {
      untrack(() => {
        if (photos.length) stale = true;
      });
    }
  });

  function report(e: CommandError) {
    if (e.kind === 'stale') stale = true;
    else error = e;
  }

  async function load() {
    loading = true;
    error = null;
    message = '';
    focused = info = null;
    viewing = null;
    photos = [];
    queue = createQueue();
    const releasedBefore = released;
    try {
      // Newest first
      photos = (await listPhotos()).reverse();
      generation += 1;
      // The camera may have gone while the list was loading
      stale = released !== releasedBefore;
      message = photos.length ? '' : 'There are no JPEG or CR2 photos on the card.';
    } catch (e) {
      const problem = asError(e);
      if (problem.kind !== 'cancelled') error = problem;
    } finally {
      loading = false;
    }
  }

  async function choose(photo: Photo) {
    focused = photo;
    info = null;
    try {
      const result = await shootingInfo(photo.id);
      if (focused?.id === photo.id) info = result;
    } catch (e) {
      report(asError(e));
    }
  }

  function view(photo: Photo) {
    viewing = photos.findIndex((p) => p.id === photo.id);
  }

  function move(step: number) {
    if (viewing === null) return;
    viewing = Math.min(Math.max(viewing + step, 0), photos.length - 1);
  }
</script>

<section>
  <div class="bar">
    <button class={{ primary: !photos.length }} onclick={load} disabled={loading}>
      {loading ? 'Loading…' : photos.length ? 'Reload' : 'Load photos'}
    </button>
    {#if loading}
      <button onclick={cancel}>Cancel</button>
    {/if}
    {#if photos.length}
      <span class="muted">{photos.length} photos</span>
    {/if}
  </div>

  {#if stale}
    <p class="notice">The camera connection was reset. Reload the photos to continue.</p>
  {/if}
  {#if error}<Problem {error} />{/if}
  {#if message}<p class="notice" role="status">{message}</p>{/if}

  <div class="body">
    <ul class="grid" aria-label="Photos on the camera">
      {#key generation}
        {#each photos as photo (photo.id)}
          <li>
            <button
              class="cell"
              aria-current={focused?.id === photo.id}
              onclick={() => choose(photo)}
              ondblclick={() => view(photo)}
            >
              <Thumb id={photo.id} {queue} onerror={report} />
              <span>{photo.name}</span>
            </button>
          </li>
        {/each}
      {/key}
    </ul>

    {#if focused}
      <aside>
        <h2>{focused.name}</h2>
        <button class="enlarge" onclick={() => view(focused!)}>View larger</button>
        <dl>
          <dt>Taken</dt>
          <dd>{info ? (info.takenAt ?? 'Unknown') : '…'}</dd>
          <dt>Aperture</dt>
          <dd>{info ? (info.aperture ?? 'Unknown') : '…'}</dd>
          <dt>Shutter speed</dt>
          <dd>{info ? (info.shutterSpeed ?? 'Unknown') : '…'}</dd>
          <dt>ISO</dt>
          <dd>{info ? (info.iso ?? 'Unknown') : '…'}</dd>
          <dt>Size</dt>
          <dd>{formatSize(focused.size)}</dd>
        </dl>
      </aside>
    {/if}
  </div>
  {#if viewing !== null && photos[viewing]}
    <Viewer photo={photos[viewing]} onmove={move} onclose={() => (viewing = null)} onerror={report} />
  {/if}
</section>

<style>
  section {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-height: 0;
  }
  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    padding: 12px 16px 0;
  }
  .muted {
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }
  .notice {
    margin: 0;
    padding: 0 16px;
  }
  .enlarge {
    margin-bottom: 12px;
  }
  .body {
    flex: 1;
    display: flex;
    min-height: 0;
    border-top: 1px solid var(--line);
  }
  .grid {
    flex: 1;
    overflow: auto;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: 8px;
    align-content: start;
    list-style: none;
    margin: 0;
    padding: 12px 16px;
  }
  .cell {
    display: grid;
    gap: 4px;
    width: 100%;
    padding: 4px;
    border: 2px solid transparent;
    background: none;
    font-size: 12px;
  }
  .cell[aria-current='true'] {
    border-color: var(--data);
    background: color-mix(in srgb, var(--data) 14%, transparent);
  }
  aside {
    width: 220px;
    padding: 16px;
    background: var(--surface);
    border-left: 1px solid var(--line);
    overflow: auto;
  }
  h2 {
    font-size: 14px;
    margin: 0 0 12px;
    overflow-wrap: anywhere;
  }
  dt {
    color: var(--muted);
    font-size: 12px;
  }
  dd {
    margin: 0 0 10px;
    font-variant-numeric: tabular-nums;
  }
</style>
