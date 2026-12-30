<script lang="ts">
  import ShieldCheck from '@lucide/svelte/icons/shield-check';
  import ShieldQuestion from '@lucide/svelte/icons/shield-question';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import ArrowRight from '@lucide/svelte/icons/arrow-right';
  import Server from '@lucide/svelte/icons/server';
  import Globe from '@lucide/svelte/icons/globe';
  import Network from '@lucide/svelte/icons/network';
  import CircleCheck from '@lucide/svelte/icons/circle-check';
  import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
  import Info from '@lucide/svelte/icons/info';
  import CircleX from '@lucide/svelte/icons/circle-x';
  import Radio from '@lucide/svelte/icons/radio';
  import Laptop from '@lucide/svelte/icons/laptop';
  import Fingerprint from '@lucide/svelte/icons/fingerprint';
  import Cable from '@lucide/svelte/icons/cable';
  import FileText from '@lucide/svelte/icons/file-text';
  import { type Workspace, time } from '$lib/workspace.svelte';
  import { connectionLabels, states } from '$lib/intelligence/checks';
  import { sourceName } from '$lib/intelligence/parse';
  import Performance from './Performance.svelte';
  let { w }: { w: Workspace } = $props();
  let connected = $derived(w.info?.state === 'connected');
  let imported = $derived(w.mode === 'Imported logs');
  let details = $derived(
    imported
      ? [
          { label: 'Log entries', value: w.logs.length.toLocaleString(), icon: FileText },
          { label: 'Sources', value: new Set(w.logs.map((l) => l.source)).size, icon: Server },
          { label: 'Client build', value: w.version, icon: Fingerprint },
        ]
      : [
          { label: 'Gateway', value: connected ? w.info?.gateway : null, icon: Server },
          { label: 'Tunnel IP', value: connected ? w.info?.vpn_ip : null, icon: Network },
          { label: 'Client version', value: w.info?.gp_version, icon: Fingerprint },
        ],
  );
  let client = $derived([
    { label: 'Portal', value: w.info?.portal, icon: Globe },
    { label: 'Device', value: w.system?.hostname, icon: Laptop },
    { label: 'Operating system', value: w.system?.os_version, icon: Server },
    { label: 'Interface', value: w.info?.tunnel_interface, icon: Cable },
    { label: 'DNS servers', value: w.info?.dns_servers.join(', '), icon: Radio },
  ]);
  const colors = { pass: '#16b688', warn: '#f5ae32', fail: '#ef5670', unknown: '#c8d2e2' };
  const order = ['pass', 'warn', 'fail', 'unknown'] as const;
  const levels = {
    error: CircleX,
    critical: CircleX,
    info: CircleCheck,
    debug: Info,
    warning: TriangleAlert,
  };
  let total = $derived(w.checks.length);
  let sections = $derived.by(() => {
    let start = 0;
    return order
      .filter((k) => w.counts[k] > 0)
      .map((k) => {
        const size = (w.counts[k] / total) * 100;
        const slice = { size, offset: start, color: colors[k] };
        start += size;
        return slice;
      });
  });
</script>

<section class="hero">
  <div class="art"></div>
  <div class="hero-content">
    <div class="row vpn-label">
      {#if connected}<ShieldCheck />{:else}<ShieldQuestion />{/if}{imported
        ? 'Offline analysis'
        : 'GlobalProtect VPN'}
    </div>
    <div class="row title">
      <i class={['dot', { connected }]}></i>{imported
        ? 'Log review'
        : connectionLabels[w.info?.state ?? 'unknown']}
    </div>
    <div class="row metrics">
      {#each details as item}
        <div class="metric">
          <div class="row gap"><item.icon />{item.label}</div>
          <strong class="ellipsis">{item.value || 'Unavailable'}</strong>
        </div>
      {/each}
    </div>
  </div>
  <button class="details" onclick={() => (w.modal = 'endpoint')}
    >View details<ChevronRight /></button
  >
</section>
<div class="grid dashboard">
  <Performance {w} />
  <section class="card summary">
    <div class="card-head">
      <h2>Diagnostic summary</h2>
      <button class="link" onclick={() => w.navigate('Diagnostics')}
        >View results<ArrowRight /></button
      >
    </div>
    <div class="row chart">
      <div class="donut">
        <svg
          viewBox="0 0 124 124"
          role="img"
          aria-label={w.counts.pass +
            ' passed, ' +
            w.counts.warn +
            ' warnings, ' +
            w.counts.fail +
            ' failed, ' +
            w.counts.unknown +
            ' unmeasured'}
        >
          {#each sections as slice}
            <circle
              cx="62"
              cy="62"
              r="53"
              transform="rotate(-90 62 62)"
              fill="none"
              stroke={slice.color}
              stroke-width="12"
              pathLength="100"
              stroke-dasharray={Math.max(0, slice.size - (sections.length > 1 ? 0.85 : 0)) + ' 100'}
              stroke-dashoffset={-slice.offset}
            />
          {/each}
        </svg>
        <div><strong>{total}</strong><small>Checks</small></div>
      </div>
      <div class="stack grow legend">
        {#each order as k}
          {#if k !== 'unknown' || w.counts.unknown}
            <div class="row">
              <i class="dot" style:color={colors[k]}></i><span class="grow"
                >{k === 'warn' ? 'Warnings' : states[k]}</span
              ><strong>{w.counts[k]}</strong>
            </div>
          {/if}
        {/each}
      </div>
    </div>
    <button class="summary-action" onclick={() => w.navigate('Diagnostics')}>
      {#if w.counts.fail + w.counts.warn}
        <TriangleAlert class="warning" /><span
          >{w.counts.warn + w.counts.fail}
          {w.counts.warn + w.counts.fail === 1 ? 'check needs' : 'checks need'} attention</span
        >
      {:else if w.counts.unknown}<Info /><span>{w.counts.unknown} unmeasured checks</span>
      {:else}<CircleCheck class="good" /><span>No warnings in this snapshot</span>{/if}
      <ChevronRight />
    </button>
  </section>
  <section class="card recent">
    <div class="card-head">
      <h2>Recent activity</h2>
      <button class="link" onclick={() => w.navigate('Log explorer')}
        >View logs<ArrowRight /></button
      >
    </div>
    {#each w.logs
      .slice(-5)
      .reverse()
      .map((entry) => ({ entry, Icon: levels[entry.severity] ?? Info })) as { entry, Icon }}
      <button class="listrow" onclick={() => w.showEvent(entry)}
        ><span class={'event-icon ' + entry.severity}><Icon /></span>
        <span class="grow ellipsis">{entry.message}</span><span class="muted source"
          >{sourceName[entry.source]}</span
        ><span class="mono muted">{time(entry.timestamp)}</span></button
      >
    {:else}
      <div class="empty">
        <h3>No recent events</h3>
        Waiting for readable GlobalProtect logs.<br /><button
          class="btn"
          onclick={() => (w.modal = 'source')}>Import logs</button
        >
      </div>
    {/each}
  </section>
  <section class="card">
    <div class="card-head">
      <h2>{imported ? 'Log sources' : 'Endpoint details'}</h2>
      <button class="link" onclick={() => (w.modal = 'endpoint')}>Details<ChevronRight /></button>
    </div>
    <div class="stack specs">
      {#if imported}
        {#each Object.entries(sourceName) as [id, name]}<div class="row">
            <span class="grow">{name}</span><b>{w.logs.filter((l) => l.source === id).length}</b>
          </div>{/each}
      {:else}
        {#each client as item}<div class="row">
            <item.icon /><span>{item.label}</span><b
              class="ellipsis"
              title={item.value ?? undefined}>{item.value || '—'}</b
            >
          </div>{/each}
      {/if}
    </div>
  </section>
</div>

<style>
  .hero {
    position: relative;
    isolation: isolate;
    background: linear-gradient(112deg, #0d203f, #11306b 73%, #0c2452);
    border-radius: 15px;
    overflow: hidden;
    color: white;
    box-shadow: 0 3px 8px #1b346017;
  }
  .art {
    position: absolute;
    z-index: -1;
    inset: 0 0 0 auto;
    width: 65%;
    background:
      linear-gradient(90deg, #10285500 70%, #081e502b),
      url(/globe.svg) 65% 35% / cover no-repeat;
    mask-image: linear-gradient(90deg, transparent, #000 38%);
    opacity: 0.98;
  }
  .hero-content {
    padding: 25px 30px 26px;
    position: relative;
    max-width: 66%;
  }
  .vpn-label {
    gap: 9px;
    color: #d4e2fa;
    font-size: 14px;
    font-weight: 520;
    letter-spacing: -0.01em;
  }
  .vpn-label :global(svg.lucide) {
    width: 20px;
    height: 20px;
    color: #b2ceff;
  }
  .title {
    font-size: clamp(28px, 2.5vw, 36px);
    font-weight: 640;
    letter-spacing: -0.04em;
    line-height: 1.3;
    margin: 9px 0 24px;
    gap: 14px;
  }
  .title i {
    width: 12px;
    height: 12px;
    background: #a2b6d9;
    box-shadow: 0 0 0 5px #b7cbf529;
    margin-left: 5px;
  }
  .title i.connected {
    background: #43e5b0;
    box-shadow:
      0 0 0 5px #38dab128,
      0 0 18px #2df5af4a;
  }
  .metrics {
    gap: 0;
  }
  .metric {
    display: grid;
    gap: 5px;
    min-width: 0;
    padding-right: clamp(14px, 2.4vw, 40px);
  }
  .metric + .metric {
    padding-left: clamp(14px, 2.4vw, 40px);
    border-left: 1px solid #c9e2ff30;
  }
  .metric div {
    color: #b4c8e9;
    font-size: 12px;
    font-weight: 460;
    white-space: nowrap;
  }
  .metric :global(svg.lucide) {
    width: 14px;
    height: 14px;
  }
  .metric strong {
    font-size: 14px;
    font-weight: 560;
    font-variant-numeric: tabular-nums;
  }
  .details {
    position: absolute;
    right: 22px;
    top: 21px;
    border: 1px solid #ffffff36;
    background: #0b204464;
    backdrop-filter: blur(12px);
    padding: 6px 10px 6px 12px;
    font-size: 12px;
    color: white;
    gap: 4px;
  }
  .details:hover {
    background: #194796;
  }
  .details :global(svg.lucide) {
    width: 14px;
  }
  .dashboard {
    grid-template-columns: minmax(0, 1.52fr) minmax(335px, 1fr);
    gap: 20px;
  }
  .summary {
    display: flex;
    flex-direction: column;
  }
  .summary .card-head {
    padding-bottom: 10px;
  }
  .chart {
    flex: 1;
    padding: 8px 7% 18px 6%;
    gap: 10%;
  }
  .donut {
    width: 44%;
    max-width: 174px;
    position: relative;
    aspect-ratio: 1;
  }
  .donut svg {
    display: block;
    width: 100%;
  }
  .donut div {
    position: absolute;
    inset: 0;
    display: grid;
    place-content: center;
    text-align: center;
  }
  .donut strong {
    font-size: 30px;
    line-height: 1.25;
    letter-spacing: -0.045em;
    font-weight: 670;
  }
  .legend {
    font-size: 13px;
    color: var(--sub);
    gap: 15px;
  }
  .legend .row {
    gap: 10px;
  }
  .legend strong {
    font-weight: 650;
    color: var(--ink);
    font-size: 14px;
  }
  .legend .dot {
    width: 9px;
    height: 9px;
  }
  .summary-action {
    width: calc(100% - 42px);
    margin: 2px 21px 19px;
    border-radius: 8px;
    background: #f6f8fc;
    padding: 12px 14px;
    text-align: left;
    font-size: 12.5px;
    gap: 9px;
    font-weight: 510;
  }
  .summary-action:hover {
    background: var(--sky);
  }
  .summary-action span {
    flex: 1;
  }
  .summary-action :global(svg:last-child) {
    color: var(--muted);
    width: 15px;
  }
  .recent .listrow {
    min-height: 48px;
    font-size: 12.5px;
    padding-top: 11px;
    padding-bottom: 11px;
    gap: 11px;
  }
  .event-icon {
    display: flex;
  }
  .event-icon.info {
    color: #10a87c;
  }
  .event-icon.warning {
    color: #e69716;
  }
  .recent .mono,
  .source {
    font-size: 11.5px;
  }
  .source {
    width: 68px;
  }
  .specs {
    padding: 6px 22px 22px;
    gap: 0;
    color: var(--sub);
    font-size: 12.5px;
  }
  .specs .row {
    gap: 9px;
    min-height: 43px;
  }
  .specs .row + .row {
    border-top: 1px solid #edf0f6;
  }
  .specs :global(svg) {
    color: #7587a1;
  }
  .specs span {
    white-space: nowrap;
  }
  .specs b {
    color: var(--ink);
    margin-left: auto;
    font-weight: 540;
  }
  @media (max-width: 1120px) {
    .dashboard {
      gap: 15px;
      grid-template-columns: minmax(0, 1.36fr) minmax(310px, 1fr);
    }
    .source {
      display: none;
    }
    .hero-content {
      max-width: 80%;
    }
    .art {
      width: 62%;
    }
    .legend {
      font-size: 12px;
    }
    .chart {
      gap: 7%;
    }
  }
  @media (max-width: 780px) {
    .dashboard {
      grid-template-columns: 1fr;
    }
    .chart {
      max-width: 490px;
      width: 100%;
      margin: auto;
    }
    .hero-content {
      padding: 21px;
      max-width: 100%;
    }
    .art {
      width: 65%;
      opacity: 0.5;
    }
    .metric + .metric {
      padding-left: 14px;
    }
    .metric {
      padding-right: 14px;
    }
  }
  @media (max-width: 520px) {
    .metric :global(svg) {
      display: none;
    }
    .metric strong {
      font-size: 12px;
    }
    .metric div {
      font-size: 10.5px;
    }
    .details {
      top: 15px;
      right: 15px;
      font-size: 11px;
    }
    .metric:last-child {
      padding-right: 0;
    }
    .metrics {
      justify-content: space-between;
    }
    .title {
      margin: 12px 0 21px;
    }
    .art {
      opacity: 0.35;
    }
    .hero-content {
      padding: 19px 15px;
    }
    .vpn-label {
      font-size: 12px;
    }
  }
</style>
