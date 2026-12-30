<script lang="ts">
  import type { CommandError } from './api';

  let { error }: { error: CommandError } = $props();
</script>

<p class="problem" role="alert">{error.message}</p>

<style>
  .problem {
    margin: 0;
    border-left: 3px solid var(--danger);
    background: var(--surface);
    padding: 12px 16px;
    user-select: text;
  }
</style>
