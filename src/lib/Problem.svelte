<script lang="ts">
  import type { CommandError } from './api';

  let { error }: { error: CommandError } = $props();
</script>

<div class="problem" role="alert">
  <p>{error.message}</p>
  {#if error.kind === 'busy'}
    <ol>
      <li>Quit Photos, Image Capture, EOS Utility and similar apps.</li>
      <li>Turn the camera off and on again, then try once more.</li>
    </ol>
    <p>If the problem remains, the macOS ptpcameradaemon may be using the camera.</p>
  {:else if error.kind === 'noCamera'}
    <ul>
      <li>Turn the camera on.</li>
      <li>Connect it directly to the Mac with a USB data cable.</li>
      <li>If auto power off has put it to sleep, half-press the shutter button.</li>
    </ul>
  {/if}
</div>

<style>
  .problem {
    border-left: 3px solid var(--danger);
    background: var(--surface);
    padding: 12px 16px;
    max-width: 68ch;
  }
  p,
  ol,
  ul {
    margin: 4px 0;
  }
</style>
