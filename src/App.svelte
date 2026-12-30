<script lang="ts">
  import { onMount } from 'svelte';
  import LayoutDashboard from '@lucide/svelte/icons/layout-dashboard';
  import Stethoscope from '@lucide/svelte/icons/stethoscope';
  import ScrollText from '@lucide/svelte/icons/scroll-text';
  import ChartNoAxesCombined from '@lucide/svelte/icons/chart-no-axes-combined';
  import Network from '@lucide/svelte/icons/network';
  import BookOpen from '@lucide/svelte/icons/book-open';
  import FolderClock from '@lucide/svelte/icons/folder-clock';
  import Settings2 from '@lucide/svelte/icons/settings-2';
  import CircleHelp from '@lucide/svelte/icons/circle-help';
  import Search from '@lucide/svelte/icons/search';
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import PanelLeft from '@lucide/svelte/icons/panel-left';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import Download from '@lucide/svelte/icons/download';
  import Activity from '@lucide/svelte/icons/activity';
  import Monitor from '@lucide/svelte/icons/monitor';
  import Database from '@lucide/svelte/icons/database';
  import Radio from '@lucide/svelte/icons/radio';
  import X from '@lucide/svelte/icons/x';
  import RefreshCw from '@lucide/svelte/icons/refresh-cw';
  import { Workspace, time, type Page } from '$lib/workspace.svelte';
  import Overview from '$lib/ui/Overview.svelte';
  import Diagnostics from '$lib/ui/Diagnostics.svelte';
  import Logs from '$lib/ui/Logs.svelte';
  import Library from '$lib/ui/Library.svelte';
  import Tools from '$lib/ui/Tools.svelte';
  import Sessions from '$lib/ui/Sessions.svelte';
  import Analysis from '$lib/ui/Analysis.svelte';
  import Preferences from '$lib/ui/Preferences.svelte';
  import Dialogs from '$lib/ui/Dialogs.svelte';

  const w = new Workspace();
  const navigation = [
    { label: 'Overview', icon: LayoutDashboard },
    { label: 'Diagnostics', icon: Stethoscope },
    { label: 'Network tools', icon: Network },
    { label: 'Log explorer', icon: ScrollText },
    { label: 'Analysis', icon: ChartNoAxesCombined },
    { label: 'Sessions', icon: FolderClock },
    { label: 'Issue library', icon: BookOpen },
    { label: 'Settings', icon: Settings2 },
    { label: 'Help', icon: CircleHelp },
  ] as const;
  let narrow = $state(false),
    menu = $state(false);
  let main: HTMLElement;
  onMount(() => {
    const mq = matchMedia('(max-width: 920px)');
    function resize() {
      narrow = mq.matches;
      menu = false;
    }
    resize();
    mq.addEventListener('change', resize);
    const unmount = w.mount();
    return () => {
      mq.removeEventListener('change', resize);
      unmount();
    };
  });
  $effect(() => {
    w.page;
    menu = false;
    main?.scrollTo(0, 0);
  });
  function navigate(label: Page) {
    menu = false;
    w.navigate(label);
  }
  function keypress(e: KeyboardEvent) {
    if (e.key === 'Escape') menu = false;
    if (w.modal || document.querySelector('dialog[open]')) {
      if (e.key === 'F5') e.preventDefault();
      return;
    }
    if (e.key === 'F5') {
      e.preventDefault();
      void w.refresh(true);
      return;
    }
    if (!e.ctrlKey && !e.metaKey) return;
    const key = e.key.toLowerCase();
    if (key === 'k') {
      e.preventDefault();
      w.modal = 'search';
      return;
    }
    if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement) return;
    const target: Page | undefined =
      ({ d: 'Diagnostics', l: 'Log explorer', n: 'Sessions' } as Record<string, Page>)[key] ||
      navigation[+key - 1]?.label;
    if (target) {
      e.preventDefault();
      navigate(target);
    }
  }
</script>

<svelte:window onkeydown={keypress} />
<div class={['shell', { mini: w.compact && !narrow, menu }]}>
  {#if menu}<button class="scrim" aria-label="Close menu" onclick={() => (menu = false)}
    ></button>{/if}
  <aside>
    <button class="brand" onclick={() => navigate('Overview')} aria-label="GP/MEDIC overview"
      ><img src="/mark.svg" alt="" /><span>GP<b>/</b>MEDIC</span></button
    >
    <nav>
      {#each navigation as item, i}
        {#if i === 0}<div class="label">Workspace</div>{:else if i === 5}<div class="label">
            Resources
          </div>{:else if i === 7}<div class="filler"></div>{/if}
        <button
          title={item.label}
          aria-label={item.label}
          aria-current={w.page === item.label ? 'page' : undefined}
          class={{ active: w.page === item.label }}
          onclick={() => navigate(item.label)}
        >
          <item.icon /><span>{item.label}</span>
          {#if item.label === 'Sessions' && w.active}<i class="dot good"></i>{/if}
        </button>
      {/each}
    </nav>
    <button
      class="device"
      title="Device details"
      onclick={() => {
        w.modal = 'endpoint';
        menu = false;
      }}
    >
      <div class="tile"><Monitor /></div>
      <span class="grow"
        ><strong class="ellipsis">{w.system?.hostname || 'Offline review'}</strong><small
          class="ellipsis">{w.system?.os_version || 'Imported logs'}</small
        ></span
      >
    </button>
  </aside>
  <section class="stage">
    <header class="row between">
      <div class="row">
        <button
          aria-label="Toggle navigation"
          class="icon"
          onclick={() => (narrow ? (menu = !menu) : (w.compact = !w.compact))}><PanelLeft /></button
        >
        <span class="divider"></span>
        <div class="row gap crumb">
          <span
            >{navigation.findIndex((n) => n.label === w.page) < 5
              ? 'Workspace'
              : w.page === 'Sessions' || w.page === 'Issue library'
                ? 'Resources'
                : 'GP/MEDIC'}</span
          ><ChevronRight /><b>{w.page}</b>
        </div>
      </div>
      <div class="row actions">
        <button class="search" aria-label="Search workspace" onclick={() => (w.modal = 'search')}
          ><Search /><span>Search</span><kbd>Ctrl K</kbd></button
        >
        <span class="divider"></span>
        <button class="source" onclick={() => (w.modal = 'source')}
          >{#if w.mode === 'Live device'}<Radio class="good" />{:else}<Database
            />{/if}{w.mode}<ChevronDown /></button
        >
      </div>
    </header>
    <main bind:this={main}>
      <div class="content stack">
        <div class="row between wrap heading">
          <div>
            <h1>{w.page}</h1>
            {#if w.page === 'Overview'}<div class="row gap updated">
                <button
                  title="Refresh readings"
                  aria-label="Refresh readings"
                  class={{ spin: w.busy }}
                  onclick={() => {
                    void w.refresh(true);
                    if (w.mode !== 'Live device')
                      w.notify('Reviewing a static snapshot. Switch sources to load new evidence.');
                  }}><RefreshCw /></button
                >{w.mode === 'Live device' ? (w.paused ? 'Paused at' : 'Updated') : 'Snapshot at'}
                {time(w.captured)}
              </div>{/if}
          </div>
          {#if ['Overview', 'Diagnostics', 'Analysis'].includes(w.page)}
            <div class="row gap wrap">
              <button class="btn" onclick={() => (w.modal = 'report')}
                ><Download />Export report</button
              >
              <button class="btn primary" disabled={w.busy || w.paused} onclick={() => w.scan()}
                ><Activity />{w.busy
                  ? 'Running…'
                  : w.page === 'Diagnostics'
                    ? 'Run again'
                    : 'Run diagnostics'}</button
              >
            </div>
          {/if}
        </div>
        {#if w.error && !w.modal}<div role="alert" class="notice fail">
            <span class="grow">{w.error}</span><button
              aria-label="Dismiss"
              onclick={() => (w.error = '')}><X /></button
            >
          </div>{/if}
        {#if w.paused}<div class="notice warn">
            <span class="grow">Display paused. Background recording continues.</span><button
              onclick={() => {
                w.paused = false;
                void w.refresh(true);
              }}>Resume</button
            >
          </div>{/if}
        {#if w.active}<button class="notice" onclick={() => navigate('Sessions')}
            ><Radio />Recording {w.active.session_name} · {w.active.log_entry_count} events <ChevronRight
            /></button
          >{/if}
        <svelte:boundary>
          {#key w.mode}
            {#if w.page === 'Overview'}<Overview {w} />
            {:else if w.page === 'Diagnostics'}<Diagnostics {w} />
            {:else if w.page === 'Log explorer'}<Logs {w} />
            {:else if w.page === 'Issue library'}<Library {w} />
            {:else if w.page === 'Network tools'}<Tools {w} />
            {:else if w.page === 'Sessions'}<Sessions {w} />
            {:else if w.page === 'Analysis'}<Analysis {w} />
            {:else}<Preferences {w} />{/if}
          {/key}
          {#snippet failed(error, reset)}<div class="notice fail">
              Unable to display {w.page}. {String(error)}<button onclick={reset}>Retry</button>
            </div>{/snippet}
        </svelte:boundary>
      </div>
    </main>
  </section>
</div>
{#if w.status}<div role="status" class="toast">{w.status}</div>{/if}
{#if w.modal}<Dialogs {w} {navigation} />{/if}

<style>
  .shell {
    display: grid;
    grid-template-columns: 218px minmax(0, 1fr);
    height: 100dvh;
    overflow: hidden;
  }
  aside,
  .stage {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  aside {
    background: white;
    border-right: 1px solid var(--line);
    z-index: 4;
    overflow-y: auto;
  }
  .brand {
    height: 72px;
    flex-shrink: 0;
    justify-content: flex-start;
    gap: 9px;
    padding: 0 24px;
    font-size: 21px;
    font-weight: 790;
    letter-spacing: -0.052em;
    color: #0e1e3b;
  }
  .brand b {
    color: var(--blue);
    margin: 0 2px;
    font-weight: 770;
  }
  .brand img {
    width: 34px;
  }
  nav {
    padding: 0 13px 18px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    flex: 1;
  }
  nav .label {
    padding: 24px 14px 9px;
    font-size: 10.5px;
    font-weight: 640;
    letter-spacing: 0.1em;
    color: #818ca0;
  }
  nav .label:first-child {
    padding-top: 20px;
  }
  nav button {
    justify-content: flex-start;
    padding: 11px 14px;
    color: #485870;
    gap: 13px;
    font-size: 13.5px;
    letter-spacing: -0.012em;
    font-weight: 520;
    border-radius: 8px;
  }
  nav :global(svg.lucide) {
    width: 18px;
    height: 18px;
    stroke-width: 1.8;
  }
  nav button:hover,
  .device:hover {
    background: #f6f8fc;
  }
  nav button.active {
    background: #ebf2ff;
    color: #1954df;
    font-weight: 630;
  }
  .filler {
    flex: 1;
    min-height: 26px;
  }
  .device {
    padding: 19px 16px 21px;
    justify-content: flex-start;
    text-align: left;
    border-radius: 0;
    border-top: 1px solid var(--line);
    font-size: 11.5px;
    gap: 10px;
  }
  .device .tile {
    background: #eef2f8;
    color: #4d627e;
  }
  .device span {
    display: grid;
    gap: 2px;
  }
  .device strong {
    font-weight: 650;
  }
  .device small {
    font-size: 11px;
  }
  header {
    padding: 0 clamp(20px, 2.65vw, 45px);
    height: 64px;
    background: white;
    border-bottom: 1px solid var(--line);
    font-size: 13px;
    color: var(--sub);
    flex-shrink: 0;
  }
  header .icon {
    margin-left: -6px;
  }
  .crumb {
    gap: 9px;
    color: var(--muted);
  }
  .crumb b {
    font-weight: 570;
    color: #24324a;
  }
  .crumb :global(svg.lucide),
  .source :global(svg.lucide:last-child) {
    width: 14px;
    height: 14px;
    color: #8896ad;
  }
  .divider {
    height: 20px;
    width: 1px;
    background: var(--line);
    margin-right: 4px;
  }
  .actions {
    gap: 18px;
  }
  .source {
    color: #45546c;
    font-size: 12.5px;
  }
  .source:hover {
    color: var(--blue);
  }
  .search {
    border: 1px solid var(--line);
    color: var(--muted);
    background: #f8f9fc;
    width: clamp(190px, 18vw, 270px);
    height: 34px;
    padding: 0 7px 0 10px;
    font-size: 12.5px;
    font-weight: 450;
  }
  .search:hover {
    border-color: #b9c9ec;
  }
  .search kbd {
    margin-left: auto;
    font: 500 10.5px 'Inter Variable';
    background: white;
    border: 1px solid var(--line);
    border-radius: 4px;
    padding: 2px 5px;
  }
  main {
    min-height: 0;
    overflow: auto;
    flex: 1;
  }
  .content {
    max-width: 1500px;
    padding: 27px clamp(20px, 2.65vw, 45px) 42px;
    margin: auto;
    gap: 20px;
  }
  .heading {
    margin-bottom: 1px;
  }
  .heading > .row {
    gap: 11px;
  }
  .updated {
    font-size: 12px;
    color: var(--muted);
    margin-top: 5px;
    font-variant-numeric: tabular-nums;
  }
  .updated :global(svg.lucide) {
    width: 13px;
    height: 13px;
  }
  .toast {
    position: fixed;
    z-index: 6;
    bottom: 25px;
    left: 50%;
    transform: translateX(-50%);
    background: #152746;
    color: white;
    box-shadow: 0 6px 30px #0d1e4238;
    padding: 12px 20px;
    border-radius: 10px;
    font-size: 13px;
    max-width: 90vw;
  }
  .mini {
    grid-template-columns: 72px minmax(0, 1fr);
  }
  .mini aside span,
  .mini aside .label,
  .mini aside i {
    display: none;
  }
  .mini aside button {
    justify-content: center;
    padding-inline: 0;
  }
  .mini nav {
    padding-top: 16px;
  }
  @media (min-width: 1550px) {
    .shell:not(.mini) {
      grid-template-columns: 245px minmax(0, 1fr);
    }
    nav {
      padding-inline: 18px;
    }
  }
  @media (max-width: 920px) {
    .shell {
      grid-template-columns: minmax(0, 1fr);
    }
    aside {
      display: none;
    }
    .menu aside {
      display: flex;
      position: absolute;
      inset: 0 auto 0 0;
      width: 230px;
    }
    .scrim {
      position: fixed;
      inset: 0;
      background: #0e193b55;
      z-index: 3;
      border-radius: 0;
    }
    .content {
      gap: 16px;
    }
  }
  @media (max-width: 650px) {
    header {
      padding: 0 16px;
      height: 54px;
    }
    .crumb span,
    .crumb :global(svg),
    .search span,
    kbd,
    .divider {
      display: none;
    }
    .search {
      background: none;
      border: none;
      padding: 5px;
      width: auto;
    }
    .actions {
      gap: 12px;
    }
    .content {
      padding: 20px 14px;
    }
    .heading > .row {
      gap: 8px;
    }
    .heading .btn {
      font-size: 12px;
    }
    .heading .row.wrap {
      width: 100%;
    }
    .heading .row.wrap button {
      flex: 1;
    }
  }
</style>
