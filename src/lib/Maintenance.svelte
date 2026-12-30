<script lang="ts">
  import {
    addMaintenance,
    asError,
    getMaintenance,
    removeMaintenance,
    type CommandError,
    type Entry,
  } from './api';
  import { formatDateTime } from './format';
  import Problem from './Problem.svelte';

  let { model }: { model: string } = $props();

  const KINDS = ['Sensor cleaning', 'Repair', 'Inspection', 'Purchase', 'Other'];
  const today = () => formatDateTime(Date.now() / 1000).slice(0, 10);

  let log = $state<Entry[]>([]);
  let date = $state(today());
  let kind = $state(KINDS[0]);
  let note = $state('');
  let error = $state<CommandError | null>(null);
  /** The entry whose removal is waiting to be confirmed */
  let removing = $state<number | null>(null);

  const entries = $derived(
    log.filter((e) => e.model === model).sort((a, b) => b.date.localeCompare(a.date) || b.id - a.id),
  );

  async function change(action: () => Promise<Entry[]>) {
    error = null;
    try {
      log = await action();
      return true;
    } catch (e) {
      error = asError(e);
      return false;
    }
  }

  change(getMaintenance);

  async function add(event: SubmitEvent) {
    event.preventDefault();
    if (await change(() => addMaintenance(model, date, kind, note.trim()))) note = '';
  }

  async function remove(id: number) {
    if (removing !== id) {
      removing = id;
      return;
    }
    removing = null;
    await change(() => removeMaintenance(id));
  }
</script>

<div>
  <form onsubmit={add}>
    <input type="date" aria-label="Date" bind:value={date} required />
    <select aria-label="What was done" bind:value={kind}>
      {#each KINDS as name (name)}
        <option>{name}</option>
      {/each}
    </select>
    <input class="note" aria-label="Note" placeholder="Note" maxlength="500" bind:value={note} />
    <button>Add</button>
  </form>
  {#if error}<Problem {error} />{/if}
  {#if entries.length}
    <ul>
      {#each entries as entry (entry.id)}
        <li>
          <span>{entry.date}</span>
          <span>{entry.kind}</span>
          <span class="text">{entry.note}</span>
          <button onclick={() => remove(entry.id)} onblur={() => (removing = null)}>
            {removing === entry.id ? 'Confirm delete' : 'Delete'}
          </button>
        </li>
      {/each}
    </ul>
  {:else}
    <p class="muted">Nothing recorded for {model} yet.</p>
  {/if}
</div>

<style>
  form,
  li {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  form {
    flex-wrap: wrap;
  }
  .note {
    flex: 1;
    min-width: 160px;
  }
  ul {
    list-style: none;
    margin: 12px 0 0;
    padding: 0;
  }
  li {
    padding: 6px 0;
    border-bottom: 1px solid var(--line);
  }
  .text {
    flex: 1;
    overflow-wrap: anywhere;
    user-select: text;
  }
  .muted {
    color: var(--muted);
  }
</style>
