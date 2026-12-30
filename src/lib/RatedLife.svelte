<script lang="ts">
  let {
    model,
    rated,
    onrate,
  }: {
    model: string;
    rated: number | null;
    /** A value that is not positive goes back to the reference rating */
    onrate: (value: number) => void;
  } = $props();

  function change(event: Event) {
    onrate(Math.round(Number((event.currentTarget as HTMLInputElement).value)));
  }
</script>

<div>
  <label>
    Rated shutter life
    <input type="number" min="1" step="1" value={rated ?? ''} onchange={change} />
  </label>
  {#if !rated}
    <p>No reference rating for {model}.</p>
  {/if}
</div>

<style>
  div {
    margin: 0 8px;
  }
  label {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  input {
    width: 110px;
  }
  p {
    margin: 4px 0 0;
    color: var(--muted);
    font-size: 12px;
  }
</style>
