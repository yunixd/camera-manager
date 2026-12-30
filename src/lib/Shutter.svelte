<script lang="ts">
  import { untrack } from 'svelte';
  import { save } from '@tauri-apps/plugin-dialog';
  import {
    asError,
    getHistory,
    readShutter,
    saveCsv,
    type CommandError,
    type Reading,
    type ShutterResult,
  } from './api';
  import Chart from './Chart.svelte';
  import { historyCsv } from './csv';
  import { formatDateTime, formatGigabytes } from './format';
  import Problem from './Problem.svelte';

  let {
    arrivals,
    connected,
    onread,
  }: {
    /** Goes up each time a camera is connected */
    arrivals: number;
    connected: boolean;
    onread: () => void;
  } = $props();

  let history = $state<Reading[]>([]);
  let count = $state<number | null>(null);
  let error = $state<CommandError | null>(null);
  let warning = $state<string | null>(null);
  let busy = $state(false);
  let status = $state<ShutterResult | null>(null);
  let exported = $state('');

  getHistory().then(
    (h) => (history = h),
    (e) => (error = asError(e)),
  );

  const latest = $derived(history.at(-1));
  const digits = $derived(String(count ?? latest?.count ?? '').padStart(6, ' ').split(''));

  /** The last connection that was read */
  let handled = 0;

  // A camera that arrives during a read is read once that one has finished
  $effect(() => {
    if (arrivals > handled && !busy) {
      handled = arrivals;
      untrack(read);
    }
  });

  async function exportHistory() {
    exported = '';
    try {
      const path = await save({
        title: 'Export the history',
        defaultPath: 'shutter-history.csv',
        filters: [{ name: 'CSV', extensions: ['csv'] }],
      });
      if (!path) return;
      await saveCsv(path, historyCsv(history));
      exported = `Exported to ${path}`;
    } catch (e) {
      error = asError(e);
    }
  }

  async function read() {
    busy = true;
    error = warning = null;
    status = null;
    try {
      const result = await readShutter();
      history = result.history;
      count = result.count;
      status = result;
      warning = result.warning;
      if (result.count === null) {
        error = { kind: 'other', message: 'The camera did not report a shutter count.' };
      }
    } catch (e) {
      error = asError(e);
    } finally {
      busy = false;
      onread();
    }
  }
</script>

<section>
  <div class="head">
    <div>
      <h1>Shutter count</h1>
      <div class="counter" aria-label={latest ? String(latest.count) : 'No reading yet'}>
        {#each digits as digit, i (i)}
          <span aria-hidden="true">{digit}</span>
        {/each}
      </div>
      {#if latest}
        <dl>
          <div>
            <dt>Camera</dt>
            <dd>{latest.model}</dd>
          </div>
          <div>
            <dt>Last read</dt>
            <dd>{formatDateTime(latest.time)}</dd>
          </div>
          {#if connected && status?.battery}
            <div>
              <dt>Battery</dt>
              <dd>{status.battery}</dd>
            </div>
          {/if}
          {#if connected && status && status.free !== null && status.total !== null}
            <div>
              <dt>Card space</dt>
              <dd>
                {formatGigabytes(status.free)} free of {formatGigabytes(status.total)}
                <meter
                  aria-label="Card space used"
                  max={status.total}
                  value={status.total - status.free}
                ></meter>
              </dd>
            </div>
          {/if}
        </dl>
      {:else}
        <p class="muted">No reading yet. Connect the camera and read it.</p>
      {/if}
    </div>
    <button class="primary" onclick={read} disabled={busy}>
      {busy ? 'Reading…' : 'Read from camera'}
    </button>
  </div>

  {#if error}<Problem {error} />{/if}
  {#if warning}<Problem error={{ kind: 'other', message: warning }} />{/if}

  {#if history.length}
    <h2>Over time</h2>
    <div>
      <button onclick={exportHistory}>Export CSV…</button>
      {#if exported}<span class="muted" role="status">{exported}</span>{/if}
    </div>
    <Chart readings={history} />
    <table>
      <thead>
        <tr><th>Date</th><th>Count</th><th>Change</th></tr>
      </thead>
      <tbody>
        {#each history.map((r, i) => ({ ...r, change: i ? r.count - history[i - 1].count : null })).reverse() as row}
          <tr>
            <td>{formatDateTime(row.time)}</td>
            <td>{row.count.toLocaleString('en-US')}</td>
            <td>{row.change === null ? '' : `+${row.change}`.replace('+-', '-')}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
</section>

<style>
  section {
    display: grid;
    gap: 20px;
    align-content: start;
    padding: 24px;
    overflow: auto;
  }
  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: end;
    justify-content: space-between;
    gap: 16px;
  }
  h1,
  h2 {
    font-size: 15px;
    margin: 0 0 10px;
  }
  h2 {
    margin-bottom: -8px;
  }
  /* The one loud element: a mechanical frame counter */
  .counter {
    display: flex;
    gap: 3px;
  }
  .counter span {
    width: 46px;
    height: 68px;
    display: grid;
    place-items: center;
    border-radius: 5px;
    background: linear-gradient(#14171a, #2b3036 48%, #1b1f23 52%, #14171a);
    color: #f4f6f8;
    font: 600 44px/1 ui-rounded, -apple-system, sans-serif;
    font-variant-numeric: tabular-nums;
    white-space: pre;
  }
  .muted {
    color: var(--muted);
    margin: 10px 0 0;
  }
  dl {
    display: flex;
    flex-wrap: wrap;
    gap: 12px 32px;
    margin: 16px 0 0;
  }
  dt {
    color: var(--muted);
    font-size: 12px;
  }
  dd {
    margin: 2px 0 0;
    font-size: 15px;
    font-variant-numeric: tabular-nums;
  }
  meter {
    display: block;
    width: 100%;
    height: 8px;
    margin-top: 4px;
  }
  table {
    border-collapse: collapse;
    max-width: 460px;
    font-variant-numeric: tabular-nums;
  }
  th,
  td {
    text-align: right;
    padding: 6px 12px;
    border-bottom: 1px solid var(--line);
  }
  th:first-child,
  td:first-child {
    text-align: left;
    padding-left: 0;
  }
  th {
    color: var(--muted);
    font-weight: 500;
  }
</style>
