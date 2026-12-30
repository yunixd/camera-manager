<script lang="ts">
  import { untrack } from 'svelte';
  import { asError, preview, shootingInfo, type CommandError, type Photo } from './api';
  import Problem from './Problem.svelte';

  let {
    photo,
    onmove,
    onclose,
    onerror,
  }: {
    photo: Photo;
    onmove: (step: number) => void;
    onclose: () => void;
    onerror: (e: CommandError) => void;
  } = $props();

  /** Degrees clockwise for the EXIF orientations a camera writes */
  const TURNS: Record<number, number> = { 3: 180, 6: 90, 8: 270 };

  let url = $state<string | null>(null);
  let error = $state<CommandError | null>(null);
  let actualSize = $state(false);

  async function turned(image: Blob, degrees: number) {
    const bitmap = await createImageBitmap(image);
    const sideways = degrees !== 180;
    const canvas = new OffscreenCanvas(
      sideways ? bitmap.height : bitmap.width,
      sideways ? bitmap.width : bitmap.height,
    );
    const context = canvas.getContext('2d')!;
    context.translate(canvas.width / 2, canvas.height / 2);
    context.rotate((degrees * Math.PI) / 180);
    context.drawImage(bitmap, -bitmap.width / 2, -bitmap.height / 2);
    bitmap.close();
    return canvas.convertToBlob({ type: 'image/jpeg', quality: 0.95 });
  }

  async function fetchImage({ id, name }: Photo) {
    const image = new Blob([await preview(id)], { type: 'image/jpeg' });
    // The JPEG inside a CR2 does not say which way up it is, unlike a JPEG file
    if (!name.toLowerCase().endsWith('.cr2')) return image;
    const degrees = TURNS[(await shootingInfo(id)).orientation ?? 1];
    return degrees ? turned(image, degrees) : image;
  }

  $effect(() => {
    const current = photo;
    let made: string | null = null;
    let gone = false;
    url = error = null;
    actualSize = false;
    untrack(() => fetchImage(current)).then(
      (image) => {
        if (!gone) url = made = URL.createObjectURL(image);
      },
      (e) => {
        if (gone) return;
        error = asError(e);
        if (error.kind === 'stale') onerror(error);
      },
    );
    return () => {
      gone = true;
      if (made) URL.revokeObjectURL(made);
    };
  });

  function show(dialog: HTMLDialogElement) {
    dialog.showModal();
  }

  function key(event: KeyboardEvent) {
    const step = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
    if (!step) return;
    event.preventDefault();
    onmove(step);
  }
</script>

<dialog {@attach show} {onclose} onkeydown={key} aria-label={photo.name}>
  <header>
    <strong>{photo.name}</strong>
    <span class="space"></span>
    <button onclick={() => onmove(-1)}>Previous</button>
    <button onclick={() => onmove(1)}>Next</button>
    <button onclick={() => (actualSize = !actualSize)} disabled={!url}>
      {actualSize ? 'Fit to window' : 'Actual size'}
    </button>
    <button onclick={onclose}>Close</button>
  </header>
  <div class={['stage', { actual: actualSize }]}>
    {#if url}
      <img src={url} alt={photo.name} />
    {:else if error}
      <Problem {error} />
    {:else}
      <p>Loading…</p>
    {/if}
  </div>
</dialog>

<style>
  dialog {
    width: 100vw;
    height: 100vh;
    max-width: none;
    max-height: none;
    margin: 0;
    padding: 0;
    border: none;
    background: var(--bg);
    color: var(--ink);
  }
  dialog[open] {
    display: flex;
    flex-direction: column;
  }
  header {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 16px;
    border-bottom: 1px solid var(--line);
  }
  .space {
    flex: 1;
  }
  .stage {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template: minmax(0, 1fr) / minmax(0, 1fr);
    place-items: center;
  }
  img {
    max-width: 100%;
    max-height: 100%;
    object-fit: contain;
  }
  .stage.actual {
    display: block;
    overflow: auto;
  }
  .actual img {
    max-width: none;
    max-height: none;
  }
</style>
