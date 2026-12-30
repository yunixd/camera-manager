<script lang="ts">
  import type { Reading } from './api';
  import { formatDateTime, niceTicks } from './format';

  let { readings }: { readings: Reading[] } = $props();

  const height = 240;
  const margin = { top: 12, right: 16, bottom: 28, left: 56 };

  let width = $state(640);
  let hovered = $state<number | null>(null);

  const ticks = $derived(
    niceTicks(
      Math.min(...readings.map((r) => r.count)),
      Math.max(...readings.map((r) => r.count)),
    ),
  );
  const first = $derived(readings[0].time);
  const last = $derived(readings[readings.length - 1].time);

  const x = (time: number) =>
    last === first
      ? (margin.left + width - margin.right) / 2
      : margin.left + ((time - first) / (last - first)) * (width - margin.left - margin.right);
  const y = (count: number) =>
    height -
    margin.bottom -
    ((count - ticks[0]) / (ticks[ticks.length - 1] - ticks[0])) *
      (height - margin.top - margin.bottom);

  const points = $derived(readings.map((r) => `${x(r.time)},${y(r.count)}`).join(' '));
  const shown = $derived(hovered === null ? null : readings[hovered]);

  function nearest(event: PointerEvent) {
    const at = event.offsetX;
    let best = 0;
    readings.forEach((r, i) => {
      if (Math.abs(x(r.time) - at) < Math.abs(x(readings[best].time) - at)) best = i;
    });
    hovered = best;
  }

  const day = (time: number) => formatDateTime(time).slice(0, 10);
</script>

<figure bind:clientWidth={width}>
  <svg
    {width}
    {height}
    role="img"
    aria-label="Shutter count over time. The table below lists every value."
    onpointermove={nearest}
    onpointerleave={() => (hovered = null)}
  >
    {#each ticks as tick (tick)}
      <line class="grid" x1={margin.left} x2={width - margin.right} y1={y(tick)} y2={y(tick)} />
      <text x={margin.left - 8} y={y(tick)} text-anchor="end" dominant-baseline="middle">
        {tick.toLocaleString('en-US')}
      </text>
    {/each}
    <text x={x(first)} y={height - 8} text-anchor={first === last ? 'middle' : 'start'}>
      {day(first)}
    </text>
    {#if day(first) !== day(last)}
      <text x={x(last)} y={height - 8} text-anchor="end">{day(last)}</text>
    {/if}
    <polyline {points} />
    {#if shown}
      <line class="cursor" x1={x(shown.time)} x2={x(shown.time)} y1={margin.top} y2={height - margin.bottom} />
      <circle cx={x(shown.time)} cy={y(shown.count)} r="5" />
    {:else}
      <circle cx={x(last)} cy={y(readings[readings.length - 1].count)} r="4" />
    {/if}
  </svg>
  {#if shown}
    <div class="tip" style:left="{Math.min(x(shown.time) + 10, width - 150)}px">
      <strong>{shown.count.toLocaleString('en-US')}</strong>
      <span>{formatDateTime(shown.time)}</span>
    </div>
  {/if}
</figure>

<style>
  figure {
    position: relative;
    margin: 0;
  }
  svg {
    display: block;
  }
  text {
    fill: var(--muted);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }
  .grid {
    stroke: var(--line);
  }
  .cursor {
    stroke: var(--muted);
  }
  polyline {
    fill: none;
    stroke: var(--data);
    stroke-width: 2;
    stroke-linejoin: round;
  }
  circle {
    fill: var(--data);
    stroke: var(--surface);
    stroke-width: 2;
  }
  .tip {
    position: absolute;
    top: 8px;
    display: grid;
    padding: 6px 10px;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 6px;
    pointer-events: none;
    white-space: nowrap;
  }
  .tip span {
    color: var(--muted);
    font-size: 12px;
  }
</style>
