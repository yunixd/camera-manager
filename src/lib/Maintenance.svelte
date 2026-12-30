<script lang="ts">
  import { untrack } from 'svelte';
  import {
    addMaintenance,
    asError,
    getMaintenance,
    removeMaintenance,
    updateMaintenance,
    type CommandError,
    type Entry,
    type Reading,
  } from './api';
  import { clearSentNote, loadDraft, saveDraft, type Draft, type Drafts, type Edits } from './drafts';
  import { formatDateTime } from './format';
  import { countOn, KINDS, lastCleaning } from './maintenance';
  import Problem from './Problem.svelte';

  let {
    model,
    drafts,
    edits,
    history,
  }: { model: string; drafts: Drafts; edits: Edits; history: Reading[] } = $props();

  const today = () => formatDateTime(Date.now() / 1000).slice(0, 10);

  let log = $state<Entry[]>([]);
  // One instance per model (the parent keys it), so the model is read once
  const owner = untrack(() => model);
  const form = $state(
    untrack(() => loadDraft(drafts, owner, { date: today(), kind: KINDS[0], note: '' })),
  );
  $effect(() => saveDraft(drafts, owner, { date: form.date, kind: form.kind, note: form.note }));
  /** The entry being edited, with the values as typed so far */
  let editing = $state(untrack(() => edits.get(owner) ?? null));
  // Kept by the parent too, so that switching cameras does not lose an edit
  $effect(() => {
    if (editing) edits.set(owner, $state.snapshot(editing));
    else edits.delete(owner);
  });
  let error = $state<CommandError | null>(null);
  /** The entry whose removal is waiting to be confirmed */
  let removing = $state<number | null>(null);

  const entries = $derived(
    log.filter((e) => e.model === model).sort((a, b) => b.date.localeCompare(a.date) || b.id - a.id),
  );
  const current = $derived(history.filter((r) => r.model === model).at(-1)?.count ?? null);
  // The app can stay open past midnight
  let day = $state(today());
  $effect(() => {
    const timer = setInterval(() => (day = today()), 60_000);
    return () => clearInterval(timer);
  });
  const cleaning = $derived(lastCleaning(entries, current, day));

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

  /** Other needs words; a note from before is kept visible so it is not lost */
  const hasNote = (values: Draft, entry?: Entry) => values.kind === 'Other' || !!entry?.note;

  async function add(event: SubmitEvent) {
    event.preventDefault();
    const sent = hasNote(form) ? form.note.trim() : '';
    const count = countOn(history, owner, form.date);
    const added = await change(() => addMaintenance(owner, form.date, form.kind, sent, count));
    if (!added) return;
    if (form.note.trim() === sent) form.note = '';
    // This form may already be gone if the camera changed while saving
    clearSentNote(drafts, owner, sent);
  }

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (!editing) return;
    const { entry, date, kind } = editing;
    const note = hasNote(editing, entry) ? editing.note.trim() : '';
    // The count belongs to the day, so it only changes when the day does
    const count = date === entry.date ? entry.count : countOn(history, owner, date);
    if (await change(() => updateMaintenance(entry.id, owner, date, kind, note, count))) {
      editing = null;
      // This form may already be gone if the camera changed while saving
      edits.delete(owner);
    }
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

{#snippet fields(values: Draft, entry?: Entry)}
  <input type="date" aria-label="Date" bind:value={values.date} required />
  <select aria-label="What was done" bind:value={values.kind}>
    {#each KINDS.includes(entry?.kind ?? KINDS[0]) ? KINDS : [...KINDS, entry!.kind] as name (name)}
      <option>{name}</option>
    {/each}
  </select>
  {#if hasNote(values, entry)}
    <input
      class="note"
      aria-label="Note"
      placeholder="What was done"
      maxlength="500"
      required={values.kind === 'Other'}
      bind:value={values.note}
    />
  {:else}
    <span class="note"></span>
  {/if}
{/snippet}

<div>
  {#if cleaning}
    <p class="summary">
      Last cleaning: {cleaning.days === 0
        ? 'today'
        : `${cleaning.days} ${cleaning.days === 1 ? 'day' : 'days'} ago`}{cleaning.shots === null
        ? ''
        : `, ${cleaning.shots.toLocaleString('en-US')} shots since`}
    </p>
  {/if}
  <form onsubmit={add}>
    {@render fields(form)}
    <button>Add</button>
  </form>
  {#if error}<Problem {error} />{/if}
  {#if entries.length}
    <ul>
      {#each entries as entry (entry.id)}
        <li>
          {#if editing?.entry.id === entry.id}
            <form onsubmit={save}>
              {@render fields(editing, entry)}
              <button>Save</button>
              <button type="button" onclick={() => (editing = null)}>Cancel</button>
            </form>
          {:else}
            <span>{entry.date}</span>
            <span>{entry.kind}</span>
            <span class="text">{entry.note}</span>
            {#if entry.count !== null}
              <span class="muted">at {entry.count.toLocaleString('en-US')} shots</span>
            {/if}
            <button
              disabled={editing !== null}
              onclick={() =>
                (editing = { entry, date: entry.date, kind: entry.kind, note: entry.note })}
            >
              Edit
            </button>
            <button onclick={() => remove(entry.id)} onblur={() => (removing = null)}>
              {removing === entry.id ? 'Confirm delete' : 'Delete'}
            </button>
          {/if}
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
  li form {
    flex: 1;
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
  .summary {
    margin: 0 0 12px;
    font-weight: 600;
  }
  .muted {
    color: var(--muted);
  }
</style>
