<script lang="ts">
  import { getVersion } from '@tauri-apps/api/app';
  import { emit } from '@tauri-apps/api/event';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { DEFAULTS, loadSettings, storeSettings, type Settings } from './settings';

  const PANES = [
    // Icons are drawn on a 24 x 24 grid
    { id: 'general', label: 'General', icon: 'M4 7h9m4 0h3M4 17h3m4 0h9M15 5v4M9 15v4' },
    { id: 'cleaning', label: 'Cleaning', icon: 'M12 3l2 7 7 2-7 2-2 7-2-7-7-2 7-2z' },
    { id: 'about', label: 'About', icon: 'M12 3a9 9 0 100 18 9 9 0 000-18zm0 8v6m0-10v.01' },
  ] as const;

  let pane = $state<(typeof PANES)[number]['id']>('general');
  let settings = $state(loadSettings());
  let version = $state('');
  getVersion().then((v) => (version = v));
  const title = $derived(PANES.find((p) => p.id === pane)!.label);

  function change(values: Partial<Settings>) {
    settings = { ...settings, ...values };
    storeSettings(settings);
    // The main window applies it at once
    emit('settings-changed', $state.snapshot(settings));
  }

  const positive = (value: number) => Number.isInteger(value) && value > 0;

  // Stored while typing, so closing the window right away does not lose it
  function amount(key: 'remindMonths' | 'remindShots', input: HTMLInputElement) {
    if (positive(input.valueAsNumber)) change({ [key]: input.valueAsNumber });
  }

  const reminders = [
    { key: 'remindMonths', label: 'After some time', field: 'Months', step: 1 },
    { key: 'remindShots', label: 'After many shots', field: 'Shots', step: 500 },
  ] as const;
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === 'Escape') getCurrentWindow().close();
  }}
/>

<div class="window">
  <aside data-tauri-drag-region>
    <nav aria-label="Settings sections">
      {#each PANES as item (item.id)}
        <button aria-current={pane === item.id ? 'page' : undefined} onclick={() => (pane = item.id)}>
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d={item.icon} /></svg>
          {item.label}
        </button>
      {/each}
    </nav>
  </aside>

  <main>
    <header data-tauri-drag-region>
      <h1 data-tauri-drag-region>{title}</h1>
    </header>

    <div class="content">
      {#if pane === 'general'}
        <div class="group">
          <label class="row">
            <span>
              Sync the camera clock
              <small>Sets it to the Mac's time when the camera is read.</small>
            </span>
            <input
              type="checkbox"
              role="switch"
              checked={settings.clockSync}
              onchange={(e) => change({ clockSync: e.currentTarget.checked })}
            />
          </label>
        </div>
      {:else if pane === 'cleaning'}
        <p class="intro">
          A reminder appears in the main window, counted from the last cleaning in the Maintenance
          log.
        </p>
        {#each reminders as reminder (reminder.key)}
          <div class="group">
            <label class="row">
              <span>{reminder.label}</span>
              <input
                type="checkbox"
                role="switch"
                checked={settings[reminder.key] !== null}
                onchange={(e) =>
                  change({ [reminder.key]: e.currentTarget.checked ? DEFAULTS[reminder.key] : null })}
              />
            </label>
            {#if settings[reminder.key] !== null}
              <label class="row">
                <span>{reminder.field}</span>
                <input
                  type="number"
                  min="1"
                  step={reminder.step === 1 ? 1 : 'any'}
                  value={settings[reminder.key]}
                  oninput={(e) => amount(reminder.key, e.currentTarget)}
                  onchange={(e) => {
                    if (!positive(e.currentTarget.valueAsNumber)) {
                      e.currentTarget.value = String(settings[reminder.key]);
                    }
                  }}
                />
              </label>
            {/if}
          </div>
        {/each}
      {:else}
        <div class="group">
          <div class="row"><span>Version</span><span class="value">{version}</span></div>
          <div class="row">
            <span>Source code</span>
            <span class="value selectable">github.com/yunixd/camera-manager</span>
          </div>
          <div class="row"><span>License</span><span class="value">MIT</span></div>
        </div>
        <p class="intro">An unofficial app, not affiliated with or endorsed by Canon.</p>
      {/if}
    </div>
  </main>
</div>

<style>
  /* Scoped to this window: the main window shares the same stylesheet */
  .window {
    display: flex;
    height: 100%;
  }
  aside {
    width: 190px;
    flex-shrink: 0;
    /* Room for the window buttons */
    padding: 48px 10px 10px;
    background: var(--surface);
    border-right: 1px solid var(--line);
  }
  nav {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  nav button {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 7px 10px;
    border: 0;
    background: none;
    text-align: left;
    font-weight: 500;
  }
  nav button[aria-current] {
    background: var(--primary);
    color: #fff;
  }
  svg {
    width: 17px;
    height: 17px;
    fill: none;
    stroke: var(--data);
    stroke-width: 1.8;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  [aria-current] svg {
    stroke: #fff;
  }
  main {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  header {
    padding: 16px 24px 8px;
  }
  h1 {
    margin: 0;
    font-size: 15px;
  }
  .content {
    overflow: auto;
    padding: 8px 24px 24px;
  }
  .group {
    margin-bottom: 12px;
    padding: 0 14px;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 10px;
  }
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    min-height: 44px;
    padding: 8px 0;
  }
  .row + .row {
    border-top: 1px solid var(--line);
  }
  small {
    display: block;
    color: var(--muted);
    font-size: 12px;
  }
  .intro {
    margin: 0 2px 12px;
    color: var(--muted);
  }
  .value {
    color: var(--muted);
  }
  .selectable {
    -webkit-user-select: text;
    user-select: text;
  }
  input[type='number'] {
    width: 96px;
    text-align: right;
  }
  input[role='switch'] {
    appearance: none;
    flex-shrink: 0;
    position: relative;
    width: 38px;
    height: 22px;
    margin: 0;
    padding: 0;
    border: 0;
    border-radius: 11px;
    background: var(--line);
    transition: background 0.15s;
  }
  input[role='switch']::after {
    content: '';
    position: absolute;
    top: 2px;
    left: 2px;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 1px 2px rgb(0 0 0 / 0.3);
    transition: transform 0.15s;
  }
  input[role='switch']:checked {
    background: var(--primary);
  }
  input[role='switch']:checked::after {
    transform: translateX(16px);
  }
  @media (prefers-reduced-motion: reduce) {
    input[role='switch'],
    input[role='switch']::after {
      transition: none;
    }
  }
</style>
