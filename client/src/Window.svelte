<!-- A window over the map. Escape, the X or a tap outside closes it. -->
<script lang="ts">
  import type { Snippet } from 'svelte'
  let { title, close, children }: { title: string; close: () => void; children: Snippet } = $props()
  let dialog: HTMLDialogElement
  $effect(() => { dialog.showModal() })
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog bind:this={dialog} onclose={close} onclick={e => { if (e.target === dialog) dialog.close() }} aria-label={title}>
  <div class="top"><h2>{title}</h2><button onclick={() => dialog.close()} aria-label="Close">
    <svg viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18" /></svg>
  </button></div>
  <div class="inside">{@render children()}</div>
</dialog>

<style>
  dialog { width: min(100% - 24px, 460px); max-height: min(76vh, 640px); margin: auto auto calc(88px + env(safe-area-inset-bottom)); padding: 0; border: 0; border-radius: 6px; background: var(--panel); color: var(--ink); overflow: hidden; }
  dialog[open] { display: grid; grid-template-rows: auto minmax(0, 1fr); }
  dialog::backdrop { background: #1c232099; }
  .top { display: flex; justify-content: space-between; align-items: center; padding: 8px 8px 8px 18px; border-bottom: 1px solid var(--line); }
  h2 { font-size: 26px; }
  button { width: 48px; height: 48px; display: grid; place-items: center; border-radius: 6px; }
  .inside { overflow-y: auto; padding: 16px 18px 20px; }
</style>
