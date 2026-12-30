<script lang="ts">
  import { asError, attachedCamera, identifyCamera } from './lib/api';
  import { failed, identified, noCamera, observe, retry, unreadable } from './lib/presence';
  import Problem from './lib/Problem.svelte';
  import Shutter from './lib/Shutter.svelte';

  const POLL_MS = 2000;

  let camera = $state.raw(noCamera);
  let arrivals = $state(0);

  async function check() {
    let id: string | null;
    try {
      id = await attachedCamera();
    } catch (e) {
      camera = unreadable(asError(e));
      return;
    }
    const next = observe(camera, id);
    camera = next.watch;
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
  <strong>Camera Manager</strong>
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
<main>
  <Shutter {arrivals} connected={camera.status === 'ready'} />
</main>

<style>
  nav {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 8px 16px;
    border-bottom: 1px solid var(--line);
    background: var(--surface);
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
  main {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  main > :global(section) {
    flex: 1;
    min-height: 0;
  }
</style>
