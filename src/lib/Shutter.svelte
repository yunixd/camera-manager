<script lang="ts">
  import { untrack } from 'svelte';
  import { listen } from '@tauri-apps/api/event';
  import { save } from '@tauri-apps/plugin-dialog';
  import {
    asError,
    getHistory,
    getMaintenance,
    readShutter,
    saveCsv,
    type CommandError,
    type Entry,
    type Reading,
    type ShutterResult,
  } from './api';
  import Chart from './Chart.svelte';
  import { historyCsv } from './csv';
  import type { Drafts, Edits } from './drafts';
  import { formatDateTime, formatDrift, formatGigabytes } from './format';
  import Life from './Life.svelte';
  import { alerts } from './life';
  import { cleaningDue, lastCleaning } from './maintenance';
  import Maintenance from './Maintenance.svelte';
  import Problem from './Problem.svelte';
  import { loadSettings, parseSettings } from './settings';

  let {
    arrivals,
    connected,
  }: {
    /** Goes up each time a camera is connected */
    arrivals: number;
    connected: boolean;
  } = $props();

  let history = $state<Reading[]>([]);
  let error = $state<CommandError | null>(null);
  let warning = $state<string | null>(null);
  let busy = $state(false);
  let status = $state<ShutterResult | null>(null);
  /** When `status` was read, in seconds */
  let readAt = $state(0);
  let exported = $state('');
  let tab = $state<'history' | 'maintenance'>('history');
  const drafts: Drafts = new Map();
  const edits: Edits = new Map();
  let settings = $state(loadSettings());
  let log = $state<Entry[]>([]);
  // Changed in the settings window
  $effect(() => {
    const unlisten = listen('settings-changed', (e) => {
      settings = parseSettings(JSON.stringify(e.payload));
    });
    return () => void unlisten.then((stop) => stop());
  });
  // The reminder needs the log even if the Maintenance tab is never opened
  getMaintenance().then(
    (l) => (log = l),
    (e) => (error = asError(e)),
  );

  getHistory().then(
    (h) => (history = h),
    (e) => (error = asError(e)),
  );

  /** A model picked from the list; otherwise the one read last is shown */
  let picked = $state<string | null>(null);
  const models = $derived([...new Set(history.map((r) => r.model))]);
  const model = $derived(picked ?? status?.model ?? history.at(-1)?.model ?? null);
  // Counts of different cameras do not belong in one chart
  const own = $derived(history.filter((r) => r.model === model));
  const latest = $derived(own.at(-1));
  /** What was read just now belongs to the camera on screen */
  const live = $derived(connected && status && status.model === model ? status : null);
  // The count just read still shows if it could not be saved
  const count = $derived(latest?.count ?? live?.count ?? null);
  // Unused wheels of the counter show a faint zero
  const digits = $derived(String(count ?? 0).padStart(6, '0').split(''));
  const lead = $derived(count === null ? 6 : 6 - String(count).length);
  /** Filled cells of the battery symbol, out of four */
  const cells = $derived(
    { Low: 0, '25%': 1, '50%': 2, '75%': 3, '100%': 4 }[live?.battery ?? ''] ?? 0,
  );
  const lowCard = $derived(
    live?.free != null && live.total != null && live.free / live.total < 0.1,
  );
  // The app can stay open past midnight
  const today = () => formatDateTime(Date.now() / 1000).slice(0, 10);
  let day = $state(today());
  $effect(() => {
    const timer = setInterval(() => (day = today()), 60_000);
    return () => clearInterval(timer);
  });
  const reminder = $derived(
    cleaningDue(
      lastCleaning(
        log.filter((e) => e.model === model),
        count,
        day,
      ),
      settings,
    ),
  );
  const warnings = $derived([
    ...(live ? alerts(live.battery, live.free, live.total) : []),
    ...(reminder ? [reminder] : []),
  ]);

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
    // A read can finish while the dialog is open and change the camera shown
    const readings = own;
    try {
      const path = await save({
        title: 'Export the history',
        defaultPath: 'shutter-history.csv',
        filters: [{ name: 'CSV', extensions: ['csv'] }],
      });
      if (!path) return;
      await saveCsv(path, historyCsv(readings));
      exported = `Exported to ${path}`;
    } catch (e) {
      error = asError(e);
    }
  }

  async function read() {
    busy = true;
    error = warning = null;
    status = null;
    picked = null;
    try {
      const result = await readShutter(settings.clockSync);
      history = result.history;
      status = result;
      readAt = Date.now() / 1000;
      warning = result.warning;
      if (result.count === null) {
        error = { kind: 'other', message: 'The camera did not report a shutter count.' };
      }
    } catch (e) {
      error = asError(e);
    } finally {
      busy = false;
    }
  }
</script>

<section>
  {#if warnings.length}
    <p class="alert" role="status">{warnings.join(' ')}</p>
  {/if}
  {#if error}<Problem {error} />{/if}
  {#if warning}<Problem error={{ kind: 'other', message: warning }} />{/if}

  <div class="deck">
    <div class="card hero">
      <div class="title">
        <h1>Shutter count</h1>
        {#if models.length > 1}
          <select
            aria-label="Camera shown"
            value={model}
            onchange={(e) => (picked = e.currentTarget.value)}
          >
            {#each models as name (name)}
              <option>{name}</option>
            {/each}
          </select>
        {:else if model}
          <span class="muted">{model}</span>
        {/if}
      </div>
      <div
        class="counter"
        role="img"
        aria-label={count === null ? 'No reading yet' : `${count} shots`}
      >
        {#each digits as digit, i (i)}
          <span class={{ unused: i < lead }}>{digit}</span>
        {/each}
      </div>
      {#if model && own.length}
        <Life history={own} />
      {:else}
        <p class="muted">Connect the camera and turn it on. It is read automatically.</p>
      {/if}
    </div>

    <div class="card info">
      <dl>
        <div class={{ low: live && cells <= 1 && live.battery }}>
          <dt>Battery</dt>
          <dd>
            <span class="battery" aria-hidden="true">
              {#each [1, 2, 3, 4] as cell (cell)}
                <i class={{ on: cell <= cells }}></i>
              {/each}
            </span>
            {live?.battery ?? '–'}
          </dd>
        </div>
        <div class={{ low: lowCard }}>
          <dt>Card free</dt>
          <dd>
            {live && live.free !== null ? formatGigabytes(live.free) : '–'}
            {#if live && live.free !== null && live.total !== null}
              <span class="note">of {formatGigabytes(live.total)}</span>
              <meter
                aria-label="Card space used"
                max={live.total}
                high={live.total * 0.9}
                optimum={0}
                value={live.total - live.free}
              ></meter>
            {/if}
          </dd>
        </div>
        <div>
          <dt>Clock</dt>
          <dd role="status">
            {#if live?.clock.status === 'synced'}
              <span class="ok">Synced</span>
              {#if Math.abs(live.clock.drift) > 1}
                <span class="note">was {formatDrift(live.clock.drift)}</span>
              {/if}
            {:else if live?.clock.status === 'failed'}
              Not synced
              <span class="note">{live.clock.message}</span>
            {:else}
              {!settings.clockSync ? 'Sync off' : live ? 'Not available' : '–'}
            {/if}
          </dd>
        </div>
        <div>
          <dt>Firmware</dt>
          <dd>{live?.firmware ?? '–'}</dd>
        </div>
        <div class="wide">
          <dt>Lens</dt>
          <dd>{live?.lens ?? '–'}</dd>
        </div>
      </dl>
      <button class="primary" onclick={read} disabled={busy}>
        {busy ? 'Reading…' : 'Read from camera'}
      </button>
      <p class="muted small">
        {#if live}
          Last read {formatDateTime(readAt)}
        {:else}
          <!-- History skips unchanged counts, so this is when the count was recorded -->
          {latest ? `Last recorded ${formatDateTime(latest.time)}` : 'Not read yet'}
        {/if}
      </p>
    </div>
  </div>

  <div class="tabs">
    <button aria-pressed={tab === 'history'} onclick={() => (tab = 'history')}>History</button>
    <button aria-pressed={tab === 'maintenance'} onclick={() => (tab = 'maintenance')}>
      Maintenance
    </button>
    {#if tab === 'history' && own.length}
      <span class="space"></span>
      {#if exported}<span class="muted small" role="status">{exported}</span>{/if}
      <button onclick={exportHistory}>Export CSV…</button>
    {/if}
  </div>

  {#if tab === 'history'}
    {#if own.length}
      <div class="history">
        <div class="card plot"><Chart readings={own} /></div>
        <div class="card rows">
          <table>
            <thead>
              <tr><th>Date</th><th>Count</th><th>Change</th></tr>
            </thead>
            <tbody>
              {#each own.map((r, i) => ({ ...r, change: i ? r.count - own[i - 1].count : null })).reverse() as row}
                <tr>
                  <td>{formatDateTime(row.time).slice(0, 10)}</td>
                  <td>{row.count.toLocaleString('en-US')}</td>
                  <td>{row.change === null ? '' : `+${row.change}`.replace('+-', '-')}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      </div>
    {:else}
      <p class="muted">Each reading is kept here, so you can see how the count grows.</p>
    {/if}
  {/if}
  <!-- Kept mounted so that a half-typed note survives switching -->
  <div class="card" hidden={tab !== 'maintenance'}>
    {#if model}
      {#key model}
        <Maintenance {model} {drafts} {edits} {history} {day} bind:log />
      {/key}
    {:else}
      <p class="muted">Read a camera first. Notes are kept for each model.</p>
    {/if}
  </div>
</section>

<style>
  section {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 16px;
    overflow: auto;
  }
  section > * {
    flex-shrink: 0;
  }
  .card {
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 10px;
    padding: 16px;
    min-width: 0;
  }
  .deck {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 300px;
    gap: 12px;
  }
  .hero,
  .info {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .title {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }
  h1 {
    font-size: 15px;
    margin: 0;
  }
  /* The one loud element: a mechanical frame counter */
  .counter {
    display: flex;
    justify-content: center;
    gap: 4px;
  }
  .counter span {
    width: 62px;
    height: 88px;
    display: grid;
    place-items: center;
    border-radius: 6px;
    background: linear-gradient(#14171a, #2b3036 48%, #1b1f23 52%, #14171a);
    color: #f4f6f8;
    font: 600 56px/1 ui-rounded, -apple-system, sans-serif;
    font-variant-numeric: tabular-nums;
  }
  .counter span.unused {
    color: #454c55;
  }
  dl {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 14px 12px;
    margin: 0;
  }
  .wide {
    grid-column: 1 / -1;
  }
  dt {
    color: var(--muted);
    font-size: 12px;
  }
  dd {
    margin: 2px 0 0;
    font-size: 17px;
    font-variant-numeric: tabular-nums;
  }
  .low dd {
    color: var(--danger);
  }
  .ok::before {
    content: '✓ ';
    color: var(--ok);
  }
  .note {
    display: block;
    color: var(--muted);
    font-size: 12px;
  }
  .battery {
    display: inline-flex;
    gap: 2px;
    margin-right: 4px;
    padding: 2px;
    border: 1.5px solid currentColor;
    border-radius: 3px;
    vertical-align: -1px;
  }
  .battery i {
    width: 4px;
    height: 9px;
  }
  .battery i.on {
    background: currentColor;
  }
  meter {
    display: block;
    width: 100%;
    height: 8px;
    margin-top: 4px;
  }
  .info button {
    margin-top: auto;
    padding: 8px;
  }
  .small {
    font-size: 12px;
  }
  .info .small {
    margin: -8px 0 0;
    text-align: center;
  }
  .muted {
    color: var(--muted);
    margin: 0;
  }
  .alert {
    margin: 0;
    padding: 8px 12px;
    border: 1px solid var(--danger);
    border-radius: 8px;
    color: var(--danger);
  }
  .tabs {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .tabs button[aria-pressed] {
    border-color: transparent;
    background: none;
  }
  .tabs button[aria-pressed='true'] {
    background: var(--line);
    font-weight: 600;
  }
  .space {
    flex: 1;
  }
  .history {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 300px;
    gap: 12px;
  }
  .plot {
    padding: 8px;
  }
  .rows {
    height: 258px;
    overflow: auto;
    padding: 0 12px;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-variant-numeric: tabular-nums;
  }
  th,
  td {
    text-align: right;
    padding: 6px 0 6px 8px;
    border-bottom: 1px solid var(--line);
  }
  th:first-child,
  td:first-child {
    text-align: left;
    padding-left: 0;
  }
  th {
    position: sticky;
    top: 0;
    background: var(--surface);
    color: var(--muted);
    font-weight: 500;
  }
  [hidden] {
    display: none;
  }
  @media (max-width: 820px) {
    .deck,
    .history {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
