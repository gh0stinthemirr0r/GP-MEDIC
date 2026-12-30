<script lang="ts">
  import Pause from '@lucide/svelte/icons/pause';
  import Play from '@lucide/svelte/icons/play';
  import Upload from '@lucide/svelte/icons/upload';
  import ArrowDownUp from '@lucide/svelte/icons/arrow-down-up';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import ChevronLeft from '@lucide/svelte/icons/chevron-left';
  import { sourceName } from '$lib/intelligence/parse';
  import { type Workspace, time } from '$lib/workspace.svelte';
  import { queryWindowsEvents } from '$lib/utils/tauri';
  let { w }: { w: Workspace } = $props();
  let search = $state(''),
    source = $state(''),
    severity = $state(''),
    reverse = $state(true),
    page = $state(0),
    loading = $state(false);
  let filtered = $derived.by(() => {
    const q = search.toLowerCase().trim();
    const matches = w.logs.filter(
      (e) =>
        (!source || e.source === source) &&
        (!severity || severity === e.severity) &&
        (!q || e.raw_line.toLowerCase().includes(q) || e.message.toLowerCase().includes(q)),
    );
    return reverse ? matches.reverse() : matches;
  });
  const size = 60;
  const index = $derived(Math.max(0, Math.min(Math.ceil(filtered.length / size) - 1, page)));
  async function windows() {
    loading = true;
    try {
      const entries = await queryWindowsEvents(6);
      if (w.mode !== 'Live device') return;
      w.includeWindows(entries);
      w.notify(
        'Read ' +
          entries.filter((l) => l.source === 'windows_event').length +
          ' Windows events from the last 6 hours.',
      );
    } catch (e) {
      w.error = String(e);
    } finally {
      loading = false;
    }
  }
</script>

<div class="card pad stack">
  <div class="row wrap between">
    <h2>{w.logs.length.toLocaleString()} loaded events</h2>
    <div class="row gap wrap">
      {#if w.mode === 'Live device'}
        <button class="btn slim" disabled={loading} onclick={windows}
          >{loading ? 'Reading…' : 'Include Windows events'}</button
        >
        <button
          class="btn slim"
          onclick={() => {
            w.paused = !w.paused;
            if (!w.paused) void w.refresh(true);
          }}
          >{#if w.paused}<Play />Resume{:else}<Pause />Pause{/if}</button
        >
      {/if}
      <button class="btn" onclick={() => (w.modal = 'source')}><Upload />Import logs</button>
    </div>
  </div>
  <div class="row gap wrap">
    <input
      type="search"
      aria-label="Filter events"
      class="grow"
      bind:value={search}
      oninput={() => (page = 0)}
      placeholder="Find text or error codes…"
    />
    <select aria-label="Log source" bind:value={source} onchange={() => (page = 0)}
      ><option value="">All sources</option>{#each Object.entries(sourceName) as [id, name]}<option
          value={id}>{name}</option
        >{/each}</select
    >
    <select aria-label="Log level" bind:value={severity} onchange={() => (page = 0)}
      ><option value="">All levels</option
      >{#each ['critical', 'error', 'warning', 'info', 'debug'] as s}<option value={s}>{s}</option
        >{/each}</select
    >
    <button
      class="btn"
      onclick={() => {
        reverse = !reverse;
        page = 0;
      }}><ArrowDownUp />{reverse ? 'Newest' : 'Oldest'}</button
    >
  </div>
</div>
<section class="card">
  <div class="card-head">
    <span class="small"
      >{filtered.length ? index * size + 1 : 0}–{Math.min((index + 1) * size, filtered.length)} of {filtered.length}
      · Local time</span
    >
    <div class="row gap">
      <button
        class="icon"
        disabled={!index}
        aria-label="Previous page"
        onclick={() => (page = index - 1)}><ChevronLeft /></button
      ><button
        class="icon"
        disabled={(index + 1) * size >= filtered.length}
        aria-label="Next page"
        onclick={() => (page = index + 1)}><ChevronRight /></button
      >
    </div>
  </div>
  {#each filtered.slice(index * size, (index + 1) * size) as e}
    <button class="listrow" onclick={() => w.showEvent(e)}>
      <span class="muted mono">{time(e.timestamp)}</span><span class="tag"
        ><span class={'pill ' + e.severity}>{e.severity}</span></span
      ><span class="source">{sourceName[e.source]}</span><span class="grow mono break"
        >{e.message.slice(0, 450)}{e.message.length > 450 ? '…' : ''}</span
      >
    </button>
  {:else}<div class="empty">
      {w.logs.length
        ? 'No events match these filters.'
        : 'No events yet. Import a log or check local file access in device details.'}
    </div>{/each}
</section>

<style>
  .listrow {
    align-items: baseline;
    min-height: 46px;
    padding-block: 11px;
  }
  .listrow .source {
    width: 78px;
    font-weight: 550;
    font-size: 12px;
  }
  .tag {
    width: 68px;
  }
  input.grow {
    min-width: 170px;
  }
  @media (max-width: 650px) {
    .listrow {
      flex-wrap: wrap;
    }
    .listrow .grow {
      flex-basis: 100%;
    }
  }
</style>
