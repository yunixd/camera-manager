<script lang="ts">
  import type { Reading } from './api';
  import { forecast, ratedCycles } from './life';

  /** The readings of one camera, oldest first. Not empty. */
  let { history }: { history: Reading[] } = $props();

  const model = $derived(history[history.length - 1].model);
  const key = (name: string) => `rated-cycles:${name}`;

  /** What the user has typed in this run, by model */
  let typed = $state<Record<string, number | null>>({});

  function stored(name: string) {
    const value = Number(localStorage.getItem(key(name)));
    return value > 0 ? value : null;
  }

  const rated = $derived(
    model in typed
      ? (typed[model] ?? ratedCycles(model))
      : (stored(model) ?? ratedCycles(model)),
  );
  const result = $derived(rated ? forecast(history, rated) : null);

  const percent = $derived(result ? Math.round(result.used * 1000) / 10 : 0);
  const years = $derived(result?.yearsLeft ?? null);

  function change(event: Event) {
    const value = Math.round(Number((event.currentTarget as HTMLInputElement).value));
    typed[model] = value > 0 ? value : null;
    if (value > 0) localStorage.setItem(key(model), String(value));
    else localStorage.removeItem(key(model));
  }
</script>

<div class="life">
  {#if result && rated}
    <!-- A scale like the exposure meter in a viewfinder -->
    <div
      class="scale"
      role="meter"
      aria-label="Shutter life used"
      aria-valuemin="0"
      aria-valuemax="100"
      aria-valuenow={Math.min(percent, 100)}
    >
      <div class={['fill', { worn: result.used >= 0.8 }]} style:width="{Math.min(percent, 100)}%"></div>
    </div>
    <div class="ends"><span>0</span><span>{rated.toLocaleString('en-US')}</span></div>
    <p>
      <strong>{percent}% used.</strong>
      {#if years === null}
        The time left is estimated after a week of readings with new shots.
      {:else if years > 50}
        More than 50 years left at your pace so far.
      {:else}
        About {years < 2 ? years.toFixed(1) : Math.round(years)} years left at your pace so far.
      {/if}
    </p>
  {:else}
    <p>There is no reference rating for {model}. Enter one to see how much is used.</p>
  {/if}
  <details open={!rated}>
    <summary>Change rated life</summary>
    <label>
      Rated shutter life
      <input type="number" min="1" step="1" value={rated ?? ''} onchange={change} />
    </label>
    <p class="muted">A rating is only a rough guide. A shutter can fail earlier or last longer.</p>
  </details>
</div>

<style>
  .scale {
    position: relative;
    height: 18px;
    /* A tick every tenth */
    background: repeating-linear-gradient(
        90deg,
        var(--muted) 0 1px,
        transparent 1px calc(10% - 0.1px)
      )
      bottom / 100% 8px no-repeat;
    border-bottom: 1px solid var(--muted);
    border-right: 1px solid var(--muted);
  }
  .fill {
    position: absolute;
    left: 0;
    bottom: 0;
    height: 5px;
    min-width: 3px;
    background: var(--data);
  }
  .fill::after {
    content: '';
    position: absolute;
    right: -5px;
    bottom: 7px;
    border: 5px solid transparent;
    border-top-color: var(--data);
  }
  .fill.worn,
  .fill.worn::after {
    border-top-color: var(--danger);
  }
  .fill.worn {
    background: var(--danger);
  }
  .ends {
    display: flex;
    justify-content: space-between;
    color: var(--muted);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }
  p {
    margin: 8px 0 0;
  }
  summary {
    margin-top: 6px;
    color: var(--muted);
    font-size: 12px;
  }
  label {
    display: block;
    margin-top: 8px;
  }
  input {
    width: 120px;
    margin-left: 8px;
  }
  .muted {
    color: var(--muted);
    font-size: 12px;
  }
</style>
