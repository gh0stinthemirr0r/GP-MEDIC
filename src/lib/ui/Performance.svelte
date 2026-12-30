<script lang="ts">
  import ChartSpline from '@lucide/svelte/icons/chart-spline';
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import type { Workspace } from '$lib/workspace.svelte';
  import { sampleLatency } from '$lib/intelligence/sample';
  let { w }: { w: Workspace } = $props();
  let range = $state(60),
    hover = $state(-1);
  let sample = $derived(w.mode === 'Sample data');
  let values = $derived(sample ? sampleLatency.slice(-range - 1) : (w.latency?.samples ?? []));
  let points = $derived.by(() => {
    const max = Math.max(40, Math.ceil(Math.max(...values) / 20) * 20);
    const coords = values.map((value, i) => ({
      x: (i * 540) / Math.max(values.length - 1, 1),
      y: 138 - (value * 138) / max,
      value,
    }));
    const d = coords
      .map(({ x, y }, i) => {
        if (!i) return 'M' + x + ' ' + y;
        const last = coords[i - 1],
          cx = (last.x + x) / 2;
        return 'C' + cx + ' ' + last.y + ' ' + cx + ' ' + y + ' ' + x + ' ' + y;
      })
      .join(' ');
    return { coords, d, max };
  });
  let last = $derived(points.coords[hover] ?? points.coords[values.length - 1]);
  let avg = $derived(values.reduce((a, v) => a + v, 0) / values.length);
  let jitter = $derived(
    values.slice(1).reduce((a, v, i) => a + Math.abs(values[i] - v), 0) /
      Math.max(1, values.length - 1),
  );
  const clock = new Intl.DateTimeFormat('en-GB', { hour: '2-digit', minute: '2-digit' });
  function tick(i: number) {
    return sample
      ? clock.format(new Date(new Date(w.captured).getTime() - (range - i) * 60000))
      : '#' + (i + 1);
  }
</script>

<section class="card perf">
  <div class="card-head">
    <h2>Network performance</h2>
    {#if sample}
      <div class="range">
        <select aria-label="Chart range" bind:value={range} onchange={() => (hover = -1)}
          ><option value={15}>Last 15 min</option><option value={30}>Last 30 min</option><option
            value={60}>Last hour</option
          ><option value={120}>Last 2 hours</option></select
        ><ChevronDown />
      </div>
    {:else if w.latency}<span class="small ellipsis">{w.latency.target.host} · ICMP</span>{/if}
  </div>
  {#if values.length}
    <div class="stats row">
      <div><small><i class="dot"></i>Latency</small><b>{Math.round(avg)} <span>ms</span></b></div>
      <div>
        <small>Jitter</small><b>{values.length > 1 ? jitter.toFixed(1) : '—'} <span>ms</span></b>
      </div>
      <div>
        <small>Packet loss</small><b
          >{sample ? '0' : w.latency?.packet_loss_pct.toFixed(1)} <span>%</span></b
        >
      </div>
    </div>
    <div class="plot">
      <div class="axis">
        {#each [4, 3, 2, 1, 0] as n}<span>{(points.max * n) / 4}</span>{/each}
      </div>
      <svg
        viewBox="0 0 540 138"
        preserveAspectRatio="none"
        role="img"
        aria-label="Round trip latency in milliseconds"
        onpointermove={(e) => {
          let r = e.currentTarget.getBoundingClientRect();
          hover = Math.round(((e.clientX - r.left) / r.width) * (values.length - 1));
        }}
        onpointerleave={() => (hover = -1)}
      >
        <defs
          ><linearGradient id="area" x1="0" y1="0" x2="0" y2="1"
            ><stop stop-color="#3076ff" stop-opacity=".27" /><stop
              offset="1"
              stop-color="#3076ff"
              stop-opacity=".025"
            /></linearGradient
          ></defs
        >
        {#each [0, 34.5, 69, 103.5, 138] as y}<path
            d={'M0 ' + y + 'h540'}
            stroke="#dae1ed"
            stroke-dasharray="3 4"
            vector-effect="non-scaling-stroke"
          />{/each}
        {#if values.length > 1}<path d={points.d + 'L540 138H0Z'} fill="url(#area)" />{/if}
        <path
          d={points.d}
          fill="none"
          stroke="#2968f1"
          stroke-width="2.25"
          vector-effect="non-scaling-stroke"
          stroke-linecap="round"
        />
      </svg>
      {#if last}<i class="point" style:left={last.x / 5.4 + '%'} style:top={last.y / 1.38 + '%'}
        ></i>{/if}
      {#if points.coords[hover]}<div
          class="tip"
          style:left={Math.min(85, Math.max(10, last.x / 5.4)) + '%'}
          style:top={last.y / 1.38 + '%'}
        >
          {tick(hover)} · {last.value} ms
        </div>{/if}
      <div class="timeline">
        {#each Array.from(new Set([0, 1, 2, 3, 4].map( (i) => Math.round(((values.length - 1) * i) / 4) ))) as i}<span
            >{tick(i)}</span
          >{/each}
      </div>
    </div>
  {:else}
    <div class="empty">
      <ChartSpline />
      <h3>{w.latency ? 'No ICMP replies' : 'No latency samples'}</h3>
      {#if w.mode === 'Live device'}Run a latency test against an approved destination.<br /><button
          class="btn"
          onclick={() => w.navigate('Network tools')}>Open network tools</button
        >
      {:else}A log import does not include live network measurements.<br /><button
          class="btn"
          onclick={() => w.navigate('Analysis')}>Analyze events</button
        >{/if}
    </div>
  {/if}
</section>

<style>
  .perf {
    display: flex;
    flex-direction: column;
    min-height: 306px;
  }
  .range {
    position: relative;
    display: flex;
    align-items: center;
  }
  .range select {
    min-height: 30px;
    padding: 5px 26px 5px 10px;
    appearance: none;
    border-color: var(--line);
    font-size: 12px;
    color: #42536d;
    font-weight: 500;
  }
  .range :global(svg.lucide) {
    pointer-events: none;
    position: absolute;
    width: 13px;
    right: 8px;
    color: var(--muted);
  }
  .stats {
    margin: 0 22px 18px;
    gap: 0;
  }
  .stats div {
    padding: 0 clamp(18px, 2.6vw, 46px);
    display: grid;
    gap: 2px;
    border-left: 1px solid var(--line);
  }
  .stats div:first-child {
    padding-left: 0;
    border: 0;
  }
  .stats div:last-child {
    padding-right: 0;
  }
  .stats small {
    display: flex;
    align-items: center;
    gap: 7px;
    white-space: nowrap;
  }
  .stats .dot {
    color: #2e71ff;
  }
  .stats b {
    font-size: 23px;
    letter-spacing: -0.04em;
    font-weight: 640;
    line-height: 1.3;
  }
  .stats span {
    font-size: 13px;
    color: var(--sub);
    font-weight: 480;
    letter-spacing: -0.01em;
  }
  .plot {
    position: relative;
    margin: 3px 27px 44px 55px;
    min-height: 116px;
    flex: 1;
    color: var(--muted);
    font-size: 11px;
    font-variant-numeric: tabular-nums;
  }
  .plot svg {
    position: absolute;
    width: 100%;
    height: 100%;
    cursor: crosshair;
    overflow: visible;
  }
  .axis,
  .timeline {
    display: flex;
    justify-content: space-between;
    position: absolute;
  }
  .axis {
    flex-direction: column;
    text-align: right;
    right: calc(100% + 13px);
    top: -8px;
    bottom: -8px;
  }
  .timeline {
    top: calc(100% + 10px);
    left: -10px;
    right: -6px;
  }
  .point,
  .tip {
    position: absolute;
    pointer-events: none;
  }
  .point {
    transform: translate(-50%, -50%);
    border: 2px solid white;
    box-shadow: 0 0 0 3px #3276ff22;
    background: #2b6ffa;
    border-radius: 50%;
    width: 10px;
    height: 10px;
  }
  .tip {
    font-size: 11.5px;
    background: #14274c;
    transform: translate(-50%, calc(-100% - 10px));
    color: white;
    border-radius: 6px;
    white-space: nowrap;
    padding: 5px 8px;
  }
  .empty {
    margin: auto;
    padding: 20px;
  }
  .empty :global(svg.lucide) {
    width: 35px;
    height: 35px;
    color: #88a3d7;
    margin-bottom: 10px;
  }
  @media (max-width: 1120px) {
    .stats div {
      padding: 0 18px;
    }
    .stats b {
      font-size: 20px;
    }
  }
  @media (max-width: 520px) {
    .stats div {
      padding: 0 13px;
    }
    .stats {
      margin-inline: 16px;
    }
    .stats small,
    .range select {
      font-size: 11px;
    }
  }
</style>
