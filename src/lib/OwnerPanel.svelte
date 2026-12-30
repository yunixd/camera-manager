<script lang="ts">
  import { asError, readOwner, writeOwner, type CommandError, type Owner } from './api';
  import { changes, copyrightFor, type OwnerForm } from './owner';
  import Problem from './Problem.svelte';

  const FIELDS = [
    { key: 'name', label: 'Owner name', max: 31 },
    { key: 'artist', label: 'Artist', max: 63 },
    { key: 'copyright', label: 'Copyright', max: 63 },
  ] as const;

  /** The camera shown, which is the only one to write to */
  let { camera }: { camera: string } = $props();

  let stored = $state<Owner | null>(null);
  let form = $state<OwnerForm>({ name: '', artist: '', copyright: '' });
  let error = $state<CommandError | null>(null);
  let busy = $state(false);
  let saved = $state(false);

  const change = $derived(stored ? changes(stored, form) : null);
  const suggestion = $derived(copyrightFor(form.artist || form.name, new Date().getFullYear()));

  async function talk(action: () => Promise<Owner>) {
    busy = true;
    error = null;
    saved = false;
    try {
      stored = await action();
      form = {
        name: stored.name ?? '',
        artist: stored.artist ?? '',
        copyright: stored.copyright ?? '',
      };
      return true;
    } catch (e) {
      error = asError(e);
      // Part of a failed save may have reached the camera, so read it again
      stored = null;
      return false;
    } finally {
      busy = false;
    }
  }

  async function save(event: SubmitEvent) {
    event.preventDefault();
    const sent = change;
    if (sent && (await talk(() => writeOwner(camera, sent)))) saved = true;
  }
</script>

<details>
  <summary>Owner and copyright</summary>
  {#if stored}
    <form onsubmit={save}>
      {#each FIELDS as field (field.key)}
        <label>
          {field.label}
          <!-- Plain ASCII only, which is all the camera holds -->
          <input
            bind:value={form[field.key]}
            maxlength={field.max}
            pattern="[ -~]*"
            title="English characters only"
            disabled={busy || stored[field.key] === null}
          />
        </label>
      {/each}
      <div class="actions">
        <button
          type="button"
          disabled={busy || !suggestion || stored.copyright === null}
          onclick={() => (form.copyright = suggestion.slice(0, 63))}
        >
          Template
        </button>
        <button class="primary" disabled={busy || !change}>
          {busy ? 'Saving…' : 'Save'}
        </button>
      </div>
    </form>
    {#if saved && !change}<p class="muted" role="status">Saved</p>{/if}
  {:else}
    <button onclick={() => talk(readOwner)} disabled={busy}>
      {busy ? 'Reading…' : 'Read'}
    </button>
  {/if}
  {#if error}<Problem {error} />{/if}
</details>

<style>
  details {
    margin-top: 16px;
  }
  summary {
    font-weight: 600;
  }
  p {
    margin: 6px 0;
  }
  form {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 2px;
    color: var(--muted);
    font-size: 12px;
  }
  input {
    color: var(--ink);
    font-size: 13px;
  }
  .actions {
    display: flex;
    justify-content: space-between;
    gap: 8px;
    flex-wrap: wrap;
  }
  .muted {
    color: var(--muted);
    font-size: 12px;
  }
</style>
