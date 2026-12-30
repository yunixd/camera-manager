<script lang="ts">
  import type { Reading } from './api';
  import { formatDateTime, niceTicks } from './format';
  import { forecast } from './life';

  let {
    readings,
    rated,
    since,
    base,
  }: {
    /** One camera, oldest first. Not empty. */
    readings: Reading[];
    rated: number | null;
    /** The readings of the shutter now in the camera, and the count it started at */
    since: Reading[];
    base: number;
  } = $props();

  const height = 240;
  const margin = { top: 12, right: 16, bottom: 28, left: 56 };
  /** How far the trend line runs on, as a share of the recorded span */
  const AHEAD = 0.35;

  let width = $state(420);
  let hovered = $state<number | null>(null);

  const first = $derived(readings[0].time);
  const last = $derived(readings[readings.length - 1]);
  /** The count at which the shutter reaches its rating */
  const limit = $derived(rated ? base + rated : null);
  const result = $derived(limit ? forecast(since, limit) : null);
  /** Where the pace so far leads, a little past the last reading */
  const ahead = $derived.by(() => {
    const at = result?.reachedAt;
    if (!limit || !at || at <= last.time) return null;
    const time = Math.min(last.time + (last.time - first) * AHEAD, at);
    const count = last.count + ((limit - last.count) * (time - last.time)) / (at - last.time);
    return { time, count };
  });
  const end = $derived(ahead?.time ?? last.time);
  const counts = $derived([...readings.map((r) => r.count), ...(ahead ? [ahead.count] : [])]);
  const ticks = $derived(niceTicks(Math.min(...counts), Math.max(...counts)));

  const x = (time: number) =>
    end === first
      ? (margin.left + width - margin.right) / 2
      : margin.left + ((time - first) / (end - first)) * (width - margin.left - margin.right);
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
  const month = (time: number) =>
    new Date(time * 1000).toLocaleDateString('en-US', { month: 'long', year: 'numeric' });
</script>

<figure bind:clientWidth={width}>
  <svg
    {width}
    {height}
    role="img"
    aria-label="Shutter count over time. The History tab lists every value."
    onpointermove={nearest}
    onpointerleave={() => (hovered = null)}
  >
    {#each ticks as tick (tick)}
      <line class="grid" x1={margin.left} x2={width - margin.right} y1={y(tick)} y2={y(tick)} />
      <text x={margin.left - 8} y={y(tick)} text-anchor="end" dominant-baseline="middle">
        {tick.toLocaleString('en-US')}
      </text>
    {/each}
    <text x={x(first)} y={height - 8} text-anchor={first === end ? 'middle' : 'start'}>
      {day(first)}
    </text>
    {#if day(first) !== day(end)}
      <text x={x(end)} y={height - 8} text-anchor="end">{day(end)}</text>
    {/if}
    <polyline {points} />
    {#if ahead}
      <line class="trend" x1={x(last.time)} y1={y(last.count)} x2={x(ahead.time)} y2={y(ahead.count)} />
    {/if}
    {#if shown}
      <line class="cursor" x1={x(shown.time)} x2={x(shown.time)} y1={margin.top} y2={height - margin.bottom} />
      <circle cx={x(shown.time)} cy={y(shown.count)} r="5" />
    {:else}
      <circle cx={x(last.time)} cy={y(last.count)} r="4" />
    {/if}
  </svg>
  {#if shown}
    <div class="tip" style:left="{Math.min(x(shown.time) + 10, width - 150)}px">
      <strong>{shown.count.toLocaleString('en-US')}</strong>
      <span>{formatDateTime(shown.time)}</span>
    </div>
  {/if}
</figure>

{#if rated}
  <p>
    {#if last.count >= limit!}
      Rating passed
    {:else if !result?.reachedAt}
      Forecast after a week of use
    {:else if result.yearsLeft! > 50}
      {rated.toLocaleString('en-US')} shots: over 50 years away
    {:else}
      {rated.toLocaleString('en-US')} shots around <strong>{month(result.reachedAt)}</strong>
    {/if}
  </p>
{/if}

<style>
  figure {
    position: relative;
    margin: 0;
  }
  svg {
    display: block;
  }
  p {
    margin: 8px 8px 0;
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
  .trend {
    stroke: var(--data);
    stroke-width: 2;
    stroke-dasharray: 5 5;
    opacity: 0.6;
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
