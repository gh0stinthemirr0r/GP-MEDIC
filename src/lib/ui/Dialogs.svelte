<script lang="ts">
  import Database from '@lucide/svelte/icons/database';
  import Radio from '@lucide/svelte/icons/radio';
  import Upload from '@lucide/svelte/icons/upload';
  import ExternalLink from '@lucide/svelte/icons/external-link';
  import Clipboard from '@lucide/svelte/icons/clipboard';
  import Download from '@lucide/svelte/icons/download';
  import BookOpen from '@lucide/svelte/icons/book-open';
  import CheckCheck from '@lucide/svelte/icons/check-check';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import { type Workspace, issues, type Page, dateTime } from '$lib/workspace.svelte';
  import { tools, toolInfo, type Tool } from '$lib/tools.svelte';
  import { sourceName } from '$lib/intelligence/parse';
  import { textReport } from '$lib/intelligence/report';
  import { parseVersion, relevance } from '$lib/intelligence/version';
  import Modal from './Modal.svelte';
  import { save } from '@tauri-apps/plugin-dialog';
  import { writeTextFile } from '@tauri-apps/plugin-fs';
  import { open } from '@tauri-apps/plugin-shell';
  import { getLogFileStatus, type LogFileStatus } from '$lib/utils/tauri';

  let { w, navigation }: { w: Workspace; navigation: readonly { label: Page }[] } = $props();
  let search = $state(''),
    version = $state(''),
    files = $state<FileList>(),
    format = $state('txt'),
    error = $state(''),
    copied = $state(false);
  let filesInfo = $state<LogFileStatus[]>([]);
  function focusInput(node: HTMLInputElement) {
    queueMicrotask(() => node.focus());
  }
  const related: Record<string, Tool> = {
    DNS: 'dns',
    Certificates: 'certificates',
    Authentication: 'clock_skew',
    Proxy: 'proxy',
    Tunnel: 'mtu',
    Installation: 'config',
    Performance: 'latency',
    Adapter: 'pangp_adapter',
    Routing: 'routes',
    Connectivity: 'latency',
    HIP: 'config',
  };
  const close = () => {
    if (w.modal === 'source' && w.busy) return;
    w.modal = '';
  };
  const locked = $derived(
    !!w.active || !!w.tools.running || w.tools.capturing || w.tools.stopping || w.tools.converting,
  );
  const content = $derived(
    format === 'txt' ? textReport(w.report) : JSON.stringify(w.report, null, 2),
  );
  const query = $derived(search.trim().toLowerCase());
  const matchedTools = $derived(
    query ? tools.filter((key) => toolInfo[key][0].toLowerCase().includes(query)) : [],
  );
  function selectTool(key: Tool) {
    if (w.tools.running) return;
    w.tools.key = key;
    w.navigate('Network tools');
  }
  const matched = $derived(
    issues
      .filter((i) =>
        (i.id + ' ' + i.title + ' ' + i.category + ' ' + i.symptoms).toLowerCase().includes(query),
      )
      .slice(0, 8),
  );
  const pages = $derived(navigation.filter((n) => n.label.toLowerCase().includes(query)));
  const info = $derived(w.info),
    item = $derived(w.issue),
    e = $derived(w.event),
    d = $derived(w.info?.detection_details);
  const tool = $derived(related[item?.category || ''] ?? 'interfaces');
  $effect(() => {
    if (w.modal === 'endpoint' && w.mode === 'Live device')
      getLogFileStatus()
        .then((r) => (filesInfo = r))
        .catch((e) => (error = String(e)));
  });
  async function copy(value: string) {
    try {
      await navigator.clipboard.writeText(value);
      copied = true;
      setTimeout(() => (copied = false), 2000);
    } catch {
      error = 'Clipboard access unavailable. Select and copy the text directly.';
    }
  }
  async function download() {
    const name = 'GP-Medic-' + new Date().toISOString().slice(0, 10) + '.' + format;
    try {
      if (w.native) {
        const path = await save({
          defaultPath: name,
          filters: [{ name: format.toUpperCase(), extensions: [format] }],
        });
        if (!path) return;
        if (!path.toLowerCase().endsWith('.' + format))
          throw Error('Choose the selected file extension.');
        await writeTextFile(path, content);
      } else {
        const obj = URL.createObjectURL(
          new Blob([content], { type: format === 'txt' ? 'text/plain' : 'application/json' }),
        );
        const a = document.createElement('a');
        a.href = obj;
        a.download = name;
        a.click();
        setTimeout(() => URL.revokeObjectURL(obj), 3000);
      }
      close();
      w.notify('Report exported.');
    } catch (e) {
      error = String(e);
    }
  }
</script>

{#if w.modal === 'source'}
  <Modal title="Data source" {close}>
    <div class="row wrap gap">
      {#if w.native}<button class="btn" disabled={w.busy || locked} onclick={() => w.live()}
          ><Radio />Live device</button
        >{/if}
      <button class="btn" disabled={w.busy || locked} onclick={() => w.sample()}
        ><Database />Sample data</button
      >
    </div>
    {#if locked}<div class="notice warn">
        Finish the current test or recording before switching sources.
      </div>{/if}
    {#if !w.native}<p>
        Live Windows diagnostics require the desktop app. Explore a sample or open local logs here.
      </p>{/if}
    <div class="stack inset">
      <h3>Import GlobalProtect logs</h3>
      <p class="small">
        Choose up to eight unpacked PanGPS, PanGPA or PanGPHip text logs. The last 8 MiB per file
        and up to 5,000 entries are analyzed in memory. Import replaces the current view.
      </p>
      <label
        >Log files<input
          type="file"
          multiple
          bind:files
          accept=".log,.txt,.old,.bak,.1,.2,.3,.4,.5,.6,.7,.8,.9,text/plain"
        /></label
      >
      <label
        >GlobalProtect build (optional)<input
          bind:value={version}
          placeholder="6.3.3-711 or 6.3.3-h3"
        /></label
      >
      {#if version && !parseVersion(version)}<p class="warn small">
          Unrecognized build. Release matching will be unavailable.
        </p>{/if}
      {#if w.error}<div role="alert" class="notice fail">{w.error}</div>{/if}
      <button
        class="btn primary"
        disabled={w.busy || !files?.length || locked}
        onclick={() => w.import(Array.from(files ?? []), version)}
        ><Upload />{w.busy ? 'Reading files…' : 'Import and analyze'}</button
      >
    </div>
    <button class="link" disabled={w.busy} onclick={() => w.navigate('Help')}
      >How to collect logs safely</button
    >
  </Modal>
{:else if w.modal === 'search'}
  <Modal title="Search GP/MEDIC" {close}>
    <input
      {@attach focusInput}
      bind:value={search}
      placeholder="Find a tool, symptom, or GPC issue…"
      aria-label="Search pages and issues"
      onkeydown={(ev) => {
        if (ev.key === 'Enter') {
          ev.preventDefault();
          if (pages[0]) w.navigate(pages[0].label);
          else if (matchedTools[0] && !w.tools.running) selectTool(matchedTools[0]);
          else if (query && matched[0]) w.showIssue(matched[0]);
        }
      }}
    />
    <div>
      {#each pages as n}<button class="listrow" onclick={() => w.navigate(n.label)}
          ><span class="grow">{n.label}</span><ChevronRight /></button
        >{/each}
      {#each matchedTools as key}
        <button class="listrow" disabled={!!w.tools.running} onclick={() => selectTool(key)}
          ><span class="grow">{toolInfo[key][0]}</span><small>Network tools</small><ChevronRight
          /></button
        >
      {/each}
      {#if query}{#each matched as item}
          <button class="listrow" onclick={() => w.showIssue(item)}
            ><BookOpen /><span class="grow">{item.title}</span><small>{item.id}</small></button
          >
        {/each}{/if}
      {#if !pages.length && !matchedTools.length && !matched.length}<div class="empty">
          No matches for this search.
        </div>{/if}
    </div>
  </Modal>
{:else if w.modal === 'issue' && item}
  <Modal title={item.id} {close}>
    <div class="row gap wrap">
      <span class="pill blue">{item.category}</span><span
        class={'pill ' + (item.status === 'fixed' ? 'good' : 'warn')}
        >{item.status === 'fixed' ? 'Addressed in' : 'Known in'} {item.release}</span
      >
    </div>
    <h2>{item.title}</h2>
    <p>{item.symptoms}</p>
    <div class="inset">
      <h3>Applies to</h3>
      <p>{item.scope}</p>
      {#if w.version}<div class="small">
          Build {w.version} · {relevance(w.version, item)}. Verify the environment before drawing
          conclusions.
        </div>{/if}
    </div>
    <div class="stack">
      <h3>How to test</h3>
      {#each item.tests as step, i}<label class="task"
          ><input type="checkbox" bind:checked={w.progress[item.id][i]} />{step}</label
        >{/each}
    </div>
    <div class="stack">
      <h3>Resolution</h3>
      {#each item.resolution as step, i}<label class="task"
          ><input
            type="checkbox"
            bind:checked={w.progress[item.id][item.tests.length + i]}
          />{step}</label
        >{/each}
    </div>
    <div class="stack gap">
      <h3 class="row gap good"><CheckCheck />Verify recovery</h3>
      <label class="task"
        ><input
          type="checkbox"
          bind:checked={w.progress[item.id][item.tests.length + item.resolution.length]}
        />{item.verify}</label
      ><small
        >Mark only steps you confirmed. Progress is included in the summary until you switch sources
        or close this window.</small
      >
    </div>
    <div class="row between wrap">
      <a
        class="row gap"
        href={item.url}
        target="_blank"
        rel="noreferrer"
        onclick={(e) => {
          if (w.native) {
            e.preventDefault();
            void open(item.url).catch((e) => (error = String(e)));
          }
        }}>Palo Alto release notes<ExternalLink /></a
      >
      <button class="btn" disabled={!!w.tools.running} onclick={() => selectTool(tool)}
        >{toolInfo[tool][0]}<ChevronRight /></button
      >
    </div>
    {#if error}<p class="fail">{error}</p>{/if}
  </Modal>
{:else if w.modal === 'report'}
  <Modal title="Export diagnostic report" {close}>
    <p>
      This summary excludes raw events, names, addresses, and device identifiers. Review the preview
      before sharing.
    </p>
    <label
      >Format<select bind:value={format}
        ><option value="txt">Plain text (.txt)</option><option value="json"
          >Structured data (.json)</option
        ></select
      ></label
    >
    <pre>{content}</pre>
    {#if error}<p class="fail">{error}</p>{/if}
    <div class="row right">
      <button class="btn" onclick={() => copy(content)}
        ><Clipboard />{copied ? 'Copied' : 'Copy'}</button
      ><button class="btn primary" onclick={download}><Download />Save report</button>
    </div>
  </Modal>
{:else if w.modal === 'endpoint'}
  <Modal title={info ? 'Connection details' : 'Import details'} {close}>
    <dl class="facts">
      <dt>Source</dt>
      <dd>{w.mode}</dd>
      <dt>Snapshot</dt>
      <dd>{dateTime(w.captured)}</dd>
      <dt>Build</dt>
      <dd>{w.version || 'Unknown'}</dd>
      {#if info}
        <dt>Machine</dt>
        <dd>{w.system?.hostname || '—'}</dd>
        <dt>Previous version</dt>
        <dd>{info.gp_previous_version || '—'}</dd>
        <dt>Agent / service</dt>
        <dd>
          {info.agent_running ? 'Running' : 'Not detected'} / {info.service_running
            ? 'Running'
            : 'Not detected'}
        </dd>
        <dt>Portal</dt>
        <dd>{info.portal || '—'}</dd>
        <dt>Gateway</dt>
        <dd>{info.gateway || '—'}</dd>
        <dt>Interface</dt>
        <dd>{info.tunnel_interface || '—'}</dd>
        <dt>VPN IP</dt>
        <dd>{info.vpn_ip || '—'}</dd>
        <dt>DNS servers</dt>
        <dd>{info.dns_servers.join(', ') || '—'}</dd>
        <dt>DNS suffixes</dt>
        <dd>{info.dns_suffixes.join(', ') || '—'}</dd>
        <dt>Last HIP send</dt>
        <dd>{info.last_hip_send ? dateTime(info.last_hip_send) : '—'}</dd>
        {#if d}
          <dt>State evidence</dt>
          <dd>{d.detection_method.replaceAll('_', ' ')}</dd>
          <dt>Registry connected</dt>
          <dd>{d.registry_is_connected ?? 'Unknown'}</dd>
          <dt>Active adapter</dt>
          <dd>{d.pangp_adapter_active ? 'Detected' : 'Not detected'}</dd>
          <dt>Active IP</dt>
          <dd>{d.pangp_adapter_ip || '—'}</dd>
        {/if}
      {/if}
      <dt>Events in view</dt>
      <dd>{w.logs.length}</dd>
    </dl>
    {#if filesInfo.length}<h3>Local log files</h3>
      {#each filesInfo as f}<div class="break small">
          {f.path}<br />{f.error || (f.exists ? (f.size_bytes ?? 0) + ' bytes' : 'Not found')}
        </div>{/each}{/if}
    {#if error}<p class="fail">{error}</p>{/if}
    <button class="btn" onclick={() => (w.modal = 'source')}>Switch data source</button>
  </Modal>
{:else if w.modal === 'event' && e}
  <Modal title="Event details" {close}>
    <div class="row wrap">
      <span class={'pill ' + e.severity}>{e.severity}</span>{sourceName[e.source]}<span
        class="small">{dateTime(e.timestamp)}</span
      >
    </div>
    <pre>{e.raw_line}</pre>
    {#if e.metadata.component}<div class="small">{e.metadata.component}</div>{/if}
    {#each w.checks.filter((c) => c.evidence.includes(e.id)) as check}<h3>{check.name}</h3>
      <p>{check.advice}</p>{/each}
    <p class="small">
      Raw events may contain confidential data. Redact sensitive fields before sharing.
    </p>
    {#if error}<p class="fail">{error}</p>{/if}
    <button class="btn" onclick={() => copy(e.raw_line)}
      ><Clipboard />{copied ? 'Copied' : 'Copy raw event'}</button
    >
  </Modal>
{/if}

<style>
  .task {
    display: flex;
    gap: 10px;
    align-items: flex-start;
    color: var(--sub);
    font-weight: 450;
    cursor: pointer;
  }
  .task input {
    margin: 2px 0 0;
  }
</style>
