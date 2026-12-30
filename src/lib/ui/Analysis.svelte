<script lang="ts">
  import { onMount } from 'svelte';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import Activity from '@lucide/svelte/icons/activity';
  import { type Workspace, dateTime } from '$lib/workspace.svelte';
  import { sourceName } from '$lib/intelligence/parse';
  import { getHealthScore, getMetricHistory } from '$lib/utils/tauri';
  import type { HealthScore, MetricPoint } from '$lib/types/health';
  let { w }: { w: Workspace } = $props();
  let health = $state.raw<HealthScore | null>(null),
    history = $state.raw<MetricPoint[]>([]),
    error = $state('');
  let hours = $state(1);
  let request = 0;
  let disconnects = $derived(
    w.logs.filter((l) =>
      /\b(disconnected|tunnel down|connection lost|vpn connection terminated|disconnect initiated)\b/i.test(l.message) &&
      !/\b(not disconnected|already disconnected|disconnected state|from disconnected|disconnected\s*->\s*connected)\b/i.test(l.message),
    ),
  );
  const sequences = $derived(
    disconnects
      .slice(-20)
      .reverse()
      .map((d) => {
        const stamp = Date.parse(d.timestamp);
        return {
          d,
          preceding: w.logs
            .slice(0, w.logs.indexOf(d))
            .filter(
              (l) =>
                Date.parse(l.timestamp) <= stamp &&
                Date.parse(l.timestamp) >= stamp - 30000,
            )
            .slice(-5),
        };
      }),
  );
  let candidates = $derived(
    w.checks.filter((c) => c.evidence.length).sort((a, b) => b.evidence.length - a.evidence.length),
  );
  let timeline = $derived(
    w.logs
      .filter(
        (e) =>
          e.severity === 'error' ||
          e.severity === 'critical' ||
          e.severity === 'warning' ||
          /gateway|tunnel|portal|auth|hip|wake|resum|network change|disconnect|adapter/i.test(
            e.message,
          ),
      )
      .slice(-100)
      .reverse(),
  );
  async function reload() {
    if (w.mode !== 'Live device') return;
    const ticket = ++request;
    try {
      const [current, samples] = await Promise.all([
        getHealthScore(),
        getMetricHistory('tunnel_availability_pct', hours),
      ]);
      if (ticket !== request) return;
      health = current;
      history = samples;
      error = '';
    } catch (e) {
      if (ticket !== request) return;
      health = null;
      history = [];
      error = String(e);
    }
  }
  onMount(() => {
    void reload();
    const timer = setInterval(reload, 30000);
    return () => clearInterval(timer);
  });
</script>

{#if w.mode === 'Live device'}
  <div class="card pad stack">
    <div class="row between">
      <h2 class="row gap"><Activity />Connection history</h2>
      <select aria-label="History range" bind:value={hours} onchange={() => {history = []; queueMicrotask(reload);}}
        ><option value={1}>Last hour</option><option value={8}>Last 8 hours</option><option
          value={24}>Last day</option
        ></select
      >
    </div>
    {#if error}<p class="fail">{error}</p>{/if}
    <p>
      {health
        ? health.overall.toFixed(1) + '% of observed polls connected · ' + health.trend
        : 'Waiting for measured connection history'}
    </p>
    {#if history.length}<div class="history">
        {#each history.slice(-180) as pt}<i
            title={dateTime(pt.timestamp) + ' · ' + pt.value.toFixed(1) + '%'}
            style:height={Math.max(2, pt.value) + '%'}
          ></i>{/each}
      </div>{/if}
    <small
      >Rolling 15-minute connected share of known states, after the first connection. Up to the last
      180 observations in this range.</small
    >
  </div>
{/if}
<div class="grid">
  <section class="card">
    <div class="card-head">
      <h2>Failure signals</h2>
      <span class="pill">{w.logs.length} events</span>
    </div>
    {#each candidates as c}
      <button
        class="listrow"
        onclick={() => w.showEvent(w.logs.findLast((e) => c.evidence.includes(e.id))!)}
      >
        <span class="grow">{c.name}</span><span class="pill warn">{c.evidence.length}</span
        ><ChevronRight />
      </button>
    {:else}<div class="empty">No matching signal in the loaded events.</div>{/each}
  </section>
  <section class="card">
    <div class="card-head">
      <h2>Release leads</h2>
      <button class="link" onclick={() => w.navigate('Issue library')}>Issue library</button>
    </div>
    {#each w.leads as lead}
      <button class="listrow" onclick={() => w.showIssue(lead.issue)}
        ><span class="pill blue">{lead.issue.id}</span><span class="grow">{lead.issue.title}</span
        ><ChevronRight /></button
      >
    {:else}<div class="empty">
        No matching version and log signature. Check the exact build in the issue library.
      </div>{/each}
  </section>
</div>
{#if disconnects.length}
  <section class="card">
    <div class="card-head">
      <h2>Disconnect evidence</h2>
      <span class="pill">{disconnects.length} messages</span>
    </div>
    {#each sequences as { d, preceding }}
      <details class="pad rule">
        <summary>{dateTime(d.timestamp)} · {d.message.slice(0, 110)}</summary>
        <p class="small">
          Related events in the preceding 30 seconds. Timing alone cannot establish the cause.
        </p>
        {#each preceding as l}<button class="listrow" onclick={() => w.showEvent(l)}
            ><span class="ellipsis">{l.message}</span></button
          >{:else}<p>No preceding timed events.</p>{/each}
      </details>
    {/each}
  </section>
{/if}
<section class="card">
  <div class="card-head">
    <h2>Connection timeline</h2>
    <button class="link" onclick={() => w.navigate('Log explorer')}>All events</button>
  </div>
  {#each timeline as l}
    <button class="listrow wrap" onclick={() => w.showEvent(l)}>
      <span class={'dot ' + l.severity}></span><span class="small"
        >{dateTime(l.timestamp)} · {sourceName[l.source]}</span
      ><span class="grow ellipsis">{l.message}</span><ChevronRight />
    </button>
  {:else}<div class="empty">No connection events in this view.</div>{/each}
</section>

<style>
  .history {
    height: 70px;
    display: flex;
    gap: 1px;
    align-items: flex-end;
  }
  .history i {
    flex: 1;
    background: var(--blue);
    max-width: 12px;
  }
</style>
