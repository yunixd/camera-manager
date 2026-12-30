<script lang="ts">
  import { asError, attachedCamera, identifyCamera } from './lib/api';
  import { failed, identified, noCamera, observe, retry, unreadable } from './lib/presence';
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

<Shutter {arrivals} {camera} onretry={() => (camera = retry(camera))} />
