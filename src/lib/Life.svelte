<script lang="ts">
  let { count, rated }: { count: number; rated: number | null } = $props();

  const percent = $derived(rated ? Math.round((count / rated) * 1000) / 10 : 0);
</script>

<div>
  <dt>Shutter wear</dt>
  <dd>{rated ? `${percent}%` : 'No rating'}</dd>
  {#if rated}
    <dd
      class="bar"
      role="meter"
      aria-label="Shutter life used"
      aria-valuemin="0"
      aria-valuemax="100"
      aria-valuenow={Math.min(percent, 100)}
    >
      <span class={{ worn: percent >= 80 }} style:width="{Math.min(percent, 100)}%"></span>
    </dd>
  {/if}
</div>

<style>
  dt {
    color: var(--muted);
    font-size: 11px;
  }
  dd {
    margin: 0;
    font-size: 17px;
    font-variant-numeric: tabular-nums;
  }
  .bar {
    height: 6px;
    margin-top: 8px;
    border-radius: 3px;
    background: var(--line);
    overflow: hidden;
    text-align: left;
  }
  .bar span {
    display: block;
    height: 100%;
    min-width: 4px;
    background: var(--data);
  }
  .bar .worn {
    background: var(--danger);
  }
</style>
