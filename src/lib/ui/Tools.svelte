<script lang="ts">
  import { onMount } from 'svelte';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import Play from '@lucide/svelte/icons/play';
  import Download from '@lucide/svelte/icons/download';
  import LoaderCircle from '@lucide/svelte/icons/loader-circle';
  import Square from '@lucide/svelte/icons/square';
  import Monitor from '@lucide/svelte/icons/monitor';
  import { dateTime, type Workspace } from '$lib/workspace.svelte';
  import { needsHost, shortcutHost, tools, toolInfo } from '$lib/tools.svelte';
  import * as api from '$lib/utils/tauri';
  import { save } from '@tauri-apps/plugin-dialog';
  import type { DiagnosticReport } from '$lib/types/diagnostics';
  import { appVersion } from '$lib/version';
  let { w }: { w: Workspace } = $props();
  let t = $derived(w.tools),
    result = $derived(t.results[t.key]),
    previous = $derived(t.prior[t.key]);
  let portal = $derived(shortcutHost(w.info?.portal, t.key)),
    gateway = $derived(shortcutHost(w.info?.gateway, t.key));
  let format = $state<'pdf' | 'xlsx'>('pdf');
  let exporting = $state(false);
  let exportError = $state('');
  async function exportFull() {
    if (exporting || t.running) return;
    exporting = true;
    exportError = '';
    const source = t;
    try {
      const path = await save({
        defaultPath: 'GP-Medic-tools.' + format,
        filters: [{ name: format.toUpperCase(), extensions: [format] }],
      });
      if (!path || w.tools !== source) return;
      const report: DiagnosticReport = {
        hostname: w.system?.hostname || 'Unknown',
        generated_at: new Date().toISOString(),
        gp_medic_version: appVersion,
        vpn_context: 'Individual tests',
        latency: null,
        dns: null,
        routes: null,
        mtu: null,
        certificates: null,
        wfp: null,
        proxy: null,
        nic_power: null,
        pangp_adapter: null,
        credential_guard: null,
        firewall: null,
        clock_skew: null,
        competing_vpns: null,
        ...t.data,
      };
      await api.exportDiagnosticReport(report, format, path);
      w.notify('Technical report saved.');
    } catch (e) {
      exportError = String(e);
    } finally {
      exporting = false;
    }
  }
  async function convertTrace() {
    const source = t;
    if (!source.trace || source.converted || source.converting) return;
    source.converting = true;
    source.error = '';
    try {
      source.converted = await api.convertCaptureTopcapng(source.trace);
      if (source === w.tools) w.notify('Converted to ' + source.converted);
    } catch (e) {
      source.error = String(e);
    } finally {
      source.converting = false;
    }
  }
  onMount(() => {
    void t.syncTrace(w);
  });
</script>

{#if w.mode !== 'Live device'}<div class="notice">
    <Monitor /><span class="grow"
      >Tool guide · Switch to a live Windows device in the desktop app to run tests.</span
    >{#if w.native}<button onclick={() => w.live()}>Use live device</button>{/if}
  </div>{/if}
<div class="box">
  <section class="card choices">
    {#each tools as key}
      <button
        class={['listrow', { chosen: t.key === key }]}
        disabled={!!t.running}
        onclick={() => {
          t.key = key;
          t.error = '';
        }}
        ><span class="grow">{toolInfo[key][0]}</span>{#if t.results[key]}<i class="dot"
          ></i>{/if}<ChevronRight /></button
      >
    {/each}
  </section>
  <div class="stack">
    {#if t.capturing && t.key !== 'capture'}
      <div class="notice">
        <span class="grow">Packet capture in progress</span><button
          disabled={t.stopping}
          onclick={() => t.finishTrace(w)}><Square />Stop capture</button
        >
      </div>
    {/if}
    <section class="card pad stack">
      <h2>{toolInfo[t.key][0]}</h2>
      <p>{toolInfo[t.key][1]}</p>
      {#if w.mode === 'Live device'}
        <form
          class="stack"
          onsubmit={(e) => {
            e.preventDefault();
            void t.run(w);
          }}
        >
          {#if needsHost(t.key)}
            <label
              >{t.key === 'dns' ? 'Approved DNS name' : 'Approved destination'}<input
                required
                maxlength="253"
                disabled={!!t.running}
                placeholder="vpn.example.com"
                bind:value={t.host}
              /></label
            >
            <div class="row wrap gap">
              {#if w.info?.portal}<button
                  type="button"
                  class="btn slim"
                  disabled={!!t.running || !portal}
                  title={portal || 'A compatible hostname is required'}
                  onclick={() => (t.host = portal)}>Use portal</button
                >{/if}
              {#if w.info?.gateway}<button
                  type="button"
                  class="btn slim"
                  disabled={!!t.running || !gateway}
                  title={gateway || 'A compatible hostname is required'}
                  onclick={() => (t.host = gateway)}>Use gateway</button
                >{/if}
            </div>
            {#if t.key === 'latency'}<label
                >Requests<select disabled={!!t.running} bind:value={t.count}
                  >{#each [5, 10, 20, 40] as n}<option value={n}>{n}</option>{/each}</select
                ></label
              >{/if}
          {:else if t.key === 'capture' && !t.capturing}
            <label class="row"
              ><input type="checkbox" disabled={!!t.running} bind:checked={t.approved} />I have
              approval to capture up to 60 seconds or 64 MB of local network traffic.</label
            >
          {/if}
          <div>
            <button
              class="btn primary"
              disabled={!!t.running ||
                (t.key === 'capture' &&
                  (t.stopping || t.converting || (!t.approved && !t.capturing)))}
            >
              {#if t.key === 'capture' && t.stopping}<LoaderCircle
                  class="spin"
                />Stopping…{:else if t.running}<LoaderCircle
                  class="spin"
                />Running…{:else if t.key === 'capture' && t.capturing}<Square />Stop capture{:else}<Play
                />{t.key === 'capture' ? 'Start capture' : 'Run test'}{/if}
            </button>
          </div>
        </form>
      {:else}
        <div class="inset">
          <h3>Before testing</h3>
          <p>
            {needsHost(t.key)
              ? 'Record the intended destination and VPN state. Run the same check against the same approved host before and after the change.'
              : 'Record the exact Windows and GlobalProtect builds. Compare results from an affected device and a working device with the same policy.'}
          </p>
        </div>
        <div class="row wrap">
          <button class="btn" onclick={() => w.navigate('Issue library')}
            >Review known issues</button
          ><button class="btn" onclick={() => (w.modal = 'source')}>Import logs</button>
        </div>
      {/if}
      {#if t.error}<div class="notice fail" role="alert">{t.error}</div>{/if}
      {#if !result && previous && !t.running && t.key !== 'capture'}<p class="small">
          The latest run did not complete. The previous reading from {dateTime(previous.time)} is excluded
          from this report.
        </p>{/if}
    </section>
    {#if result}
      <section class="card pad stack">
        <h2>Last result</h2>
        <small>{dateTime(result.time)} · {result.target || 'Local device'}</small>
        <h3 class="break">{result.summary}</h3>
        {#each result.warnings.slice(0, 8) as issue}<div class="notice warn">{issue}</div>{/each}
        {#if previous && previous.target === result.target && t.key !== 'capture'}<p class="small">
            Previous · {dateTime(previous.time)} · {previous.summary}
          </p>{/if}
        {#if t.key === 'capture' && t.trace && !t.capturing}
          {#if t.converted}<p class="break">PCAPNG · {t.converted}</p>
          {:else}<button class="btn" disabled={t.converting} onclick={convertTrace}
              >{t.converting ? 'Converting…' : 'Convert to PCAPNG'}</button
            >
          {/if}
        {/if}
        <details>
          <summary>Technical evidence</summary>
          <pre>{JSON.stringify(result.data, null, 2)}</pre>
        </details>
      </section>
    {/if}
    {#if Object.keys(t.data).length}
      <section class="card pad stack">
        <h2>Technical report</h2>
        <p class="small">
          Includes device and network details from the most recent result of each supported test.
          Keep this report internal.
        </p>
        <div class="row">
          <select aria-label="Report type" disabled={exporting} bind:value={format}
            ><option value="pdf">PDF</option><option value="xlsx">Excel</option></select
          ><button class="btn" disabled={!!t.running || exporting} onclick={exportFull}
            ><Download />Export {Object.keys(t.data).length}
            {Object.keys(t.data).length === 1 ? 'test' : 'tests'}</button
          >
        </div>
        {#if exportError}<div class="notice fail" role="alert">{exportError}</div>{/if}
      </section>
    {/if}
  </div>
</div>

<style>
  .box {
    display: grid;
    grid-template-columns: 234px minmax(0, 1fr);
    gap: 18px;
    align-items: start;
  }
  .choices .listrow {
    min-height: 43px;
    padding: 9px 15px;
    font-size: 12.5px;
    font-weight: 540;
  }
  .choices .listrow.chosen {
    background: var(--sky);
    color: var(--blue);
  }
  .choices .listrow :global(svg) {
    width: 14px;
  }
  @media (max-width: 720px) {
    .box {
      grid-template-columns: 1fr;
    }
    .choices {
      max-height: 215px;
      overflow: auto;
    }
  }
</style>
