<script lang="ts">
  import { asError, attachedCamera, identifyCamera } from './lib/api';
  import Photos from './lib/Photos.svelte';
  import { failed, identified, noCamera, observe, retry, unreadable } from './lib/presence';
  import Problem from './lib/Problem.svelte';
  import Shutter from './lib/Shutter.svelte';

  const POLL_MS = 2000;

  const views = ['Shutter count', 'Photos'];
  let view = $state(views[0]);
  let released = $state(0);
  let camera = $state.raw(noCamera);
  let arrivals = $state(0);

  async function check() {
    let id: string | null;
    try {
      id = await attachedCamera();
    } catch (e) {
      const next = unreadable(camera, asError(e));
      camera = next.watch;
      if (next.lost) released += 1;
      return;
    }
    const next = observe(camera, id);
    camera = next.watch;
    // The photo list belongs to the camera that was there before
    if (next.lost) released += 1;
    if (!next.identify) return;
    try {
      camera = identified(camera, await identifyCamera());
      arrivals += 1;
    } catch (e) {
      camera = failed(camera, asError(e));
    }
  }

  $effect(() => {
    let timer: ReturnType<typeof setTimeout>;
    let stopped = false;
    // The next check is scheduled after this one ends, so they never overlap
    async function poll() {
      await check();
      if (!stopped) timer = setTimeout(poll, POLL_MS);
    }
    poll();
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  });
</script>

<nav>
  {#each views as name (name)}
    <button aria-current={view === name ? 'page' : undefined} onclick={() => (view = name)}>
      {name}
    </button>
  {/each}
  <span class="camera" role="status">
    <span class={['dot', { on: camera.status === 'ready' }]}></span>
    {#if camera.status === 'ready'}
      {camera.model}
    {:else if camera.status === 'connecting'}
      Connecting…
    {:else if camera.status === 'failed'}
      Could not connect
    {:else}
      No camera
    {/if}
  </span>
  {#if camera.status === 'failed'}
    <button onclick={() => (camera = retry(camera))}>Retry</button>
  {/if}
</nav>
{#if camera.status === 'failed' && camera.error}
  <Problem error={camera.error} />
{/if}
<!-- Both stay mounted so the photo list survives switching views -->
<div class="view" hidden={view !== views[0]}>
  <Shutter {arrivals} connected={camera.status === 'ready'} onread={() => (released += 1)} />
</div>
<div class="view" hidden={view !== views[1]}>
  <Photos {released} />
</div>

<style>
  nav {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 8px 16px;
    border-bottom: 1px solid var(--line);
    background: var(--surface);
  }
  nav button {
    border-color: transparent;
    background: none;
  }
  nav button[aria-current] {
    background: var(--line);
    font-weight: 600;
  }
  .camera {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-left: auto;
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    border: 1px solid var(--muted);
  }
  .dot.on {
    border-color: var(--data);
    background: var(--data);
  }
  .view {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .view[hidden] {
    display: none;
  }
  .view > :global(section) {
    flex: 1;
    min-height: 0;
  }
</style>
