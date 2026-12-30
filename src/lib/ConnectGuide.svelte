<script lang="ts">
  import type { CommandError } from './api';

  let { error }: { error: CommandError | null } = $props();
</script>

{#snippet camera(on: boolean)}
  <path d="M8 22h22l8-14h30l8 14h22a6 6 0 0 1 6 6v46a6 6 0 0 1-6 6H8a6 6 0 0 1-6-6V28a6 6 0 0 1 6-6z" />
  <circle cx="53" cy="51" r="21" />
  <circle cx="53" cy="51" r="11" />
  <rect class={['pill', { on }]} x="72" y="-6" width="56" height="22" rx="11" />
  <circle class="knob" cx={on ? 119 : 81} cy="5" r="8" />
  <text x={on ? 92 : 108} y="9">{on ? 'ON' : 'OFF'}</text>
{/snippet}

<div class="guide">
  {#if error}
    <p class="error" role="alert">{error.message}</p>
  {/if}
  <h2>{error ? "Can't reach the camera? Restart it." : 'Connect your camera'}</h2>
  <ol>
    <li>
      <svg viewBox="0 -8 132 90" aria-hidden="true">{@render camera(false)}</svg>
      <span>Turn the camera off</span>
    </li>
    <li>
      <svg viewBox="-2 -6 146 90" aria-hidden="true">
        <path d="M0 0h34a6 6 0 0 1 6 6v64a6 6 0 0 1-6 6H0" />
        <rect class="solid" x="30" y="31" width="10" height="14" rx="1" />
        <rect x="66" y="33" width="14" height="10" />
        <rect x="80" y="27" width="30" height="22" rx="4" />
        <path d="M110 38c22 0 14 34 34 34" />
        <path class="arrow" d="M48 14h44M55 7l-7 7 7 7M85 7l7 7-7 7" />
      </svg>
      <span>{error ? 'Reconnect the USB cable' : 'Plug in the USB cable'}</span>
    </li>
    <li>
      <svg viewBox="0 -8 132 90" aria-hidden="true">{@render camera(true)}</svg>
      <span>{error ? 'Turn it back on' : 'Turn the camera on'}</span>
    </li>
  </ol>
  {#if error?.kind === 'busy'}
    <p class="muted">Quit Photos, Image Capture and EOS Utility.</p>
  {/if}
</div>

<style>
  .guide {
    display: flex;
    flex-direction: column;
    gap: 10px;
    width: 100%;
  }
  h2 {
    margin: 0;
    font-size: 15px;
    text-align: center;
  }
  p {
    margin: 0;
  }
  .error {
    color: var(--danger);
    text-align: center;
    user-select: text;
  }
  .muted {
    color: var(--muted);
    font-size: 12px;
    text-align: center;
  }
  ol {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin: 0;
    padding: 0;
    list-style: none;
    counter-reset: step;
  }
  li {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 14px;
    border-radius: 10px;
    background: var(--surface);
    counter-increment: step;
  }
  li span {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  li span::before {
    content: counter(step);
    display: grid;
    place-items: center;
    flex-shrink: 0;
    width: 22px;
    height: 22px;
    border-radius: 50%;
    background: var(--ink);
    color: var(--bg);
    font-size: 12px;
    font-weight: 600;
  }
  svg {
    width: 110px;
    height: 70px;
    flex-shrink: 0;
    fill: none;
    stroke: currentColor;
    stroke-width: 2.5;
    stroke-linejoin: round;
    stroke-linecap: round;
  }
  .solid {
    fill: currentColor;
  }
  .arrow {
    stroke: var(--data);
    stroke-width: 3.5;
  }
  .pill {
    fill: var(--muted);
    stroke: none;
  }
  .pill.on {
    fill: var(--primary);
  }
  .knob {
    fill: #fff;
    stroke: none;
  }
  text {
    fill: #fff;
    stroke: none;
    font-size: 12px;
    font-weight: 700;
    text-anchor: middle;
  }
</style>
