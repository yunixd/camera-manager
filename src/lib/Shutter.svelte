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
  import ConnectGuide from './ConnectGuide.svelte';
  import { historyCsv } from './csv';
  import type { Drafts, Edits } from './drafts';
  import { formatDateTime, formatDrift, formatGigabytes } from './format';
  import Life from './Life.svelte';
  import { alerts, loadRated, storeRated } from './life';
  import { cleaningDue, lastCleaning } from './maintenance';
  import Maintenance from './Maintenance.svelte';
  import OwnerPanel from './OwnerPanel.svelte';
  import type { Watch } from './presence';
  import Problem from './Problem.svelte';
  import RatedLife from './RatedLife.svelte';
  import { loadSettings, parseSettings } from './settings';

  let {
    arrivals,
    camera,
    onretry,
  }: {
    /** Goes up each time a camera is connected */
    arrivals: number;
    camera: Watch;
    onretry: () => void;
  } = $props();

  const connected = $derived(camera.status === 'ready');
  // Icons are drawn on a 24 x 24 grid
  const TABS = [
    {
      name: 'Camera',
      icon: 'M3 8h4l2-3h6l2 3h4v11H3zM12 10a3.5 3.5 0 100 7 3.5 3.5 0 000-7z',
    },
    { name: 'History', icon: 'M12 3a9 9 0 100 18 9 9 0 000-18zM12 7v5l3 2' },
    { name: 'Chart', icon: 'M4 4v16h16M7 15l4-5 3 3 5-6' },
    { name: 'Care', icon: 'M14.5 6.5a4 4 0 015-5l-3 3 .5 2.5 2.5.5 3-3a4 4 0 01-5 5L8 19a2.1 2.1 0 01-3-3z' },
  ] as const;
  const EXPORT = 'M12 15V3M8 7l4-4 4 4M6 11H4v10h16V11h-2';

  let history = $state<Reading[]>([]);
  let error = $state<CommandError | null>(null);
  let warning = $state<string | null>(null);
  let busy = $state(false);
  let status = $state<ShutterResult | null>(null);
  /** When `status` was read, in seconds */
  let readAt = $state(0);
  let exported = $state('');
  let tab = $state<(typeof TABS)[number]['name']>('Camera');
  let loaded = $state(false);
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
    (h) => {
      history = h;
      loaded = true;
    },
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
  const lowBattery = $derived(live?.battery === 'Low' || live?.battery === '25%');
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
  // Entered by the user; read again when the camera shown changes
  let entered = $state(0);
  const rated = $derived.by(() => {
    void entered;
    return model ? loadRated(model) : null;
  });
  function rate(value: number) {
    if (!model) return;
    storeRated(model, value);
    entered += 1;
  }

  /** Why the camera cannot be reached, if that is the problem */
  const unreachable = $derived(
    camera.status === 'failed'
      ? camera.error
      : error?.kind === 'busy' || error?.kind === 'noCamera'
        ? error
        : null,
  );
  /** Nothing to show yet: the first run */
  const fresh = $derived(loaded && !history.length && !status && camera.status === 'none');

  function again() {
    if (camera.status === 'failed') onretry();
    else read();
  }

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

<header>
  <nav aria-label="Views">
    {#each TABS as item (item.name)}
      <button
        aria-label={item.name}
        title={item.name}
        aria-current={tab === item.name ? 'page' : undefined}
        onclick={() => (tab = item.name)}
      >
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d={item.icon} /></svg>
      </button>
    {/each}
  </nav>
  <button
    aria-label="Export CSV"
    title="Export CSV"
    onclick={exportHistory}
    disabled={!own.length}
  >
    <svg viewBox="0 0 24 24" aria-hidden="true"><path d={EXPORT} /></svg>
  </button>
</header>

<main>
  {#if exported}<p class="muted small" role="status">{exported}</p>{/if}
  {#if warnings.length}
    <p class="alert" role="status">{warnings.join(' · ')}</p>
  {/if}
  <!-- The connection guide already says it on the Camera tab -->
  {#if error && !(tab === 'Camera' && error === unreachable)}<Problem {error} />{/if}
  {#if warning}<Problem error={{ kind: 'other', message: warning }} />{/if}

  {#if models.length > 1 && !(tab === 'Camera' && (unreachable || fresh))}
    <select
      aria-label="Camera shown"
      value={model}
      onchange={(e) => (picked = e.currentTarget.value)}
    >
      {#each models as name (name)}
        <option>{name}</option>
      {/each}
    </select>
  {/if}

  {#if tab === 'Camera'}
    <div class="stack">
      {#if unreachable || fresh}
        <ConnectGuide error={unreachable} />
        {#if unreachable}
          <button class="primary" onclick={again} disabled={busy}>Try again</button>
        {/if}
      {:else}
        <dl class="facts">
          <div>
            <dt>Camera model</dt>
            <dd>{model ?? (camera.model || 'No camera')}</dd>
            {#if !live}
              <dd class="muted small">
                {#if camera.status === 'connecting'}
                  Connecting…
                {:else if connected && !picked}
                  Connected
                {:else}
                  Not connected
                {/if}
              </dd>
            {/if}
          </div>
          {#if live?.lens}
            <div>
              <dt>Lens</dt>
              <dd>{live.lens}</dd>
            </div>
          {/if}
          {#if live?.serial}
            <div>
              <dt>Serial number</dt>
              <dd>{live.serial}</dd>
            </div>
          {/if}
          <div>
            <dt>Shutter count</dt>
            <dd class="count">{count?.toLocaleString('en-US') ?? '–'}</dd>
          </div>
          {#if model && count !== null}
            <Life {count} {rated} />
          {/if}
        </dl>
        <dl class="state">
          <div class={{ low: lowBattery }}>
            <dt>Battery</dt>
            <dd>{live?.battery ?? '–'}</dd>
          </div>
          <div class={{ low: lowCard }}>
            <dt>Card free</dt>
            <dd title={live?.total != null ? `of ${formatGigabytes(live.total)}` : undefined}>
              {live && live.free !== null ? formatGigabytes(live.free) : '–'}
            </dd>
          </div>
          <div>
            <dt>Clock</dt>
            <dd
              role="status"
              title={live?.clock.status === 'synced' && Math.abs(live.clock.drift) > 1
                ? `Was ${formatDrift(live.clock.drift)}`
                : (live?.clock.message ?? undefined)}
            >
              {#if live?.clock.status === 'synced'}
                Synced
              {:else if live?.clock.status === 'failed'}
                Not synced
              {:else}
                {!settings.clockSync ? 'Off' : '–'}
              {/if}
            </dd>
          </div>
          <div>
            <dt>Firmware</dt>
            <dd>{live?.firmware ?? '–'}</dd>
          </div>
        </dl>
        <button
          class={['read', { busy }]}
          aria-label={busy ? 'Reading…' : 'Read from camera'}
          title="Read from camera"
          onclick={read}
          disabled={busy}
        >
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <path d="M20 12a8 8 0 11-2.3-5.6M20 3v5h-5" />
          </svg>
        </button>
        <p class="muted small">
          {#if live}
            Last read {formatDateTime(readAt)}
          {:else}
            <!-- History skips unchanged counts, so this is when the count was recorded -->
            {latest ? `Last recorded ${formatDateTime(latest.time)}` : 'Not read yet'}
          {/if}
        </p>
      {/if}
    </div>
  {:else if tab === 'History'}
    {#if own.length}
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
    {:else}
      <p class="muted">No readings yet</p>
    {/if}
  {:else if tab === 'Chart'}
    {#if own.length}
      <Chart readings={own} {rated} />
      {#if model}
        <RatedLife {model} {rated} onrate={rate} />
      {/if}
    {:else}
      <p class="muted">No readings yet</p>
    {/if}
  {/if}
  <!-- Kept mounted so that a half-typed note survives switching -->
  <div hidden={tab !== 'Care'}>
    {#if model}
      {#key model}
        <Maintenance {model} {drafts} {edits} {history} {day} bind:log />
      {/key}
    {:else}
      <p class="muted">No camera read yet</p>
    {/if}
    <!-- Goes to the attached camera, so only offered while it is the one shown -->
    {#if live}
      {#key `${arrivals} ${live.model}`}
        <OwnerPanel camera={live.model} />
      {/key}
    {/if}
  </div>
</main>

<style>
  header {
    display: flex;
    justify-content: space-between;
    padding: 6px 12px;
    border-bottom: 1px solid var(--line);
  }
  nav {
    display: flex;
    gap: 4px;
  }
  header button {
    display: grid;
    place-items: center;
    width: 34px;
    height: 28px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--muted);
  }
  nav button[aria-current] {
    background: var(--line);
    color: var(--ink);
  }
  header svg,
  .read svg {
    width: 18px;
    height: 18px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.7;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  main {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-height: 0;
    overflow: auto;
    padding: 16px;
  }
  main > :global(*) {
    flex-shrink: 0;
  }
  select {
    align-self: center;
  }
  .stack {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 14px;
    text-align: center;
    width: 100%;
    /* Centred while the window has room */
    margin: auto 0;
  }
  dl {
    width: 100%;
    margin: 0;
  }
  dt {
    color: var(--muted);
    font-size: 11px;
  }
  dd {
    margin: 0;
    font-variant-numeric: tabular-nums;
  }
  /* A name above each value, one after the other */
  .facts {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 18px 16px;
    border-radius: 10px;
    background: var(--surface);
  }
  .facts dd {
    font-size: 17px;
  }
  .facts .count {
    font-size: 40px;
    font-weight: 300;
    line-height: 1.15;
  }
  .facts dd.small {
    font-size: 12px;
  }
  .state {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
  }
  .low dd {
    color: var(--danger);
  }
  .read {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    padding: 0;
    border-radius: 50%;
  }
  .busy svg {
    animation: turn 1s linear infinite;
  }
  @keyframes turn {
    to {
      transform: rotate(360deg);
    }
  }
  .small {
    font-size: 12px;
  }
  p.muted {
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
    color: var(--muted);
    font-weight: 500;
  }
  [hidden] {
    display: none;
  }
</style>
