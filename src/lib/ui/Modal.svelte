<script lang="ts">
  import { onMount, type Snippet } from 'svelte';
  import X from '@lucide/svelte/icons/x';
  let { title, close, children }: { title: string; close: () => void; children: Snippet } =
    $props();
  let dialog: HTMLDialogElement;
  onMount(() => {
    const element = dialog;
    element.showModal();
    return () => element.close();
  });
</script>

<dialog
  bind:this={dialog}
  oncancel={(event) => {
    event.preventDefault();
    close();
  }}
  aria-label={title}
>
  <section class="row between">
    <h2>{title}</h2>
    <button class="icon" aria-label="Close" onclick={close}><X /></button>
  </section>
  <div class="stack">{@render children()}</div>
</dialog>

<style>
  dialog {
    border: none;
    padding: 0;
    width: min(586px, 92vw);
    max-height: 86dvh;
    border-radius: 17px;
    box-shadow: 0 24px 90px #05163535;
    color: inherit;
    background: white;
  }
  dialog::backdrop {
    background: rgba(10, 22, 44, 0.42);
    backdrop-filter: blur(2px);
  }
  section {
    padding: 15px 22px;
    border-bottom: 1px solid var(--line);
    background: white;
    position: sticky;
    top: 0;
    z-index: 3;
  }
  section h2 {
    font-size: 18px;
  }
  .stack {
    padding: 22px;
  }
</style>
