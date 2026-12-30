<script lang="ts">
  import { thumbnail, type CommandError, asError } from './api';
  import type { createQueue } from './queue';

  let {
    id,
    queue,
    onerror,
  }: { id: number; queue: ReturnType<typeof createQueue>; onerror: (e: CommandError) => void } =
    $props();

  let url = $state<string | null>(null);
  let failed = $state(false);

  /** Fetches the thumbnail once the cell is near the visible area. */
  function lazy(node: HTMLElement) {
    let withdraw: (() => void) | null = null;
    let gone = false;
    const observer = new IntersectionObserver(
      ([entry]) => {
        withdraw?.();
        withdraw = null;
        if (!entry.isIntersecting || url || failed) return;
        withdraw = queue.add(async () => {
          try {
            const bytes = await thumbnail(id);
            if (!gone) url = URL.createObjectURL(new Blob([bytes], { type: 'image/jpeg' }));
          } catch (e) {
            failed = true;
            onerror(asError(e));
          }
        });
      },
      { rootMargin: '200px' },
    );
    observer.observe(node);
    return () => {
      gone = true;
      withdraw?.();
      observer.disconnect();
      if (url) URL.revokeObjectURL(url);
    };
  }
</script>

<div {@attach lazy}>
  {#if url}
    <img src={url} alt="" />
  {:else}
    <span>{failed ? 'No preview' : ''}</span>
  {/if}
</div>

<style>
  div {
    aspect-ratio: 4 / 3;
    display: grid;
    place-items: center;
    background: #1b1f23;
    color: #9aa3ad;
    font-size: 12px;
    overflow: hidden;
  }
  img {
    width: 100%;
    height: 100%;
    object-fit: contain;
  }
</style>
