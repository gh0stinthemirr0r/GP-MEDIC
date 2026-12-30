<script lang="ts">
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import BookOpen from '@lucide/svelte/icons/book-open';
  import CircleCheck from '@lucide/svelte/icons/circle-check';
  import CircleHelp from '@lucide/svelte/icons/circle-help';
  import CircleX from '@lucide/svelte/icons/circle-x';
  import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
  import Upload from '@lucide/svelte/icons/upload';
  import { type Workspace, time, issues } from '$lib/workspace.svelte';
  import { states, type Result } from '$lib/intelligence/checks';
  let { w }: { w: Workspace } = $props();
  let filter = $state('All'),
    expanded = $state('');
  const icons = { pass: CircleCheck, warn: TriangleAlert, fail: CircleX, unknown: CircleHelp };
  const filters = ['All', 'Attention', 'Passed', 'Unmeasured', 'Changed'];
  const changes = $derived(
    w.checks.filter((c) =>
      w.previous?.some((prev) => prev.name === c.name && prev.state !== c.state),
    ),
  );
  const byId = $derived(new Map(w.logs.map((e) => [e.id, e])));
  const shown = $derived(
    w.checks.filter(
      (c) =>
        filter === 'All' ||
        (filter === 'Attention'
          ? ['fail', 'warn'].includes(c.state)
          : filter === 'Changed'
            ? changes.includes(c)
            : states[c.state] === filter),
    ),
  );
</script>

<div class="card pad stack">
  <div class="row between wrap">
    <div>
      <h2>Endpoint & log checks</h2>
      <div class="small">
        {w.mode} · {w.logs.length.toLocaleString()} events · {w.lastRun
          ? 'Last run ' + time(w.lastRun)
          : 'Current snapshot'}
      </div>
    </div>
    <button class="btn" onclick={() => (w.modal = 'source')}><Upload />Import logs</button>
  </div>
  <div class="row wrap">
    {#each Object.keys(states) as Result[] as key}
      <span class={'pill ' + key}>{w.counts[key]} {states[key]}</span>
    {/each}
  </div>
  <p class="small">
    Endpoint checks use the latest device state. A passed log check means no matching failure signal
    was found in the loaded events. Use <button
      class="link"
      onclick={() => w.navigate('Network tools')}>Network tools</button
    > to test a destination.
  </p>
</div>
{#if w.review.length}<div class="row wrap gap">
    {#each w.review as review}<button
        class="btn slim"
        onclick={() => w.showIssue(issues.find((i) => i.id === review.id)!)}
        >{review.id} · {review.steps}/{review.total} steps {review.verified
          ? '· Verified'
          : ''}</button
      >{/each}
  </div>{/if}
{#if w.leads.length}
  <section class="card">
    <div class="card-head">
      <h2 class="row gap"><BookOpen />Possible release matches</h2>
      <button class="link" onclick={() => w.navigate('Issue library')}>All issues</button>
    </div>
    {#each w.leads as lead}
      <button class="listrow" onclick={() => w.showIssue(lead.issue)}
        ><span class="pill blue">{lead.issue.id}</span>
        <div class="grow">
          {lead.issue.title}
          <div class="small ellipsis">{w.logs[lead.index].message}</div>
        </div>
        <ChevronRight /></button
      >
    {/each}
  </section>
{/if}
<section class="card">
  <div class="tabs">
    {#each filters as label}<button
        class={{ active: filter === label }}
        onclick={() => (filter = label)}
        >{label}{label === 'Changed' && w.previous ? ' (' + changes.length + ')' : ''}</button
      >{/each}
  </div>
  {#each shown.map((check) => ({ check, Icon: icons[check.state] })) as { check, Icon }}
    <button
      class="listrow rule"
      aria-expanded={expanded === check.name}
      onclick={() => (expanded = expanded === check.name ? '' : check.name)}
    >
      <Icon class={check.state} />
      <div class="grow">
        <h3>{check.name}</h3>
        <div class="small break">{check.detail}</div>
      </div>
      <span class={'pill ' + check.state}>{states[check.state]}</span>
      {#if expanded === check.name}<ChevronDown />{:else}<ChevronRight />{/if}
    </button>
    {#if expanded === check.name}
      <div class="guidance stack gap">
        <div class="label">{check.group} · Test and verify</div>
        <p>{check.advice}</p>
        {#each check.evidence
          .slice(-5)
          .reverse()
          .map((id) => byId.get(id)!) as entry}
          <button class="listrow" onclick={() => w.showEvent(entry)}
            ><span class="mono muted">{time(entry.timestamp)}</span><span class="grow ellipsis"
              >{entry.message}</span
            ><ChevronRight /></button
          >
        {/each}
        {#if !check.evidence.length}<div>
            <button class="link" onclick={() => w.navigate('Issue library')}
              >Browse related release notes</button
            >
          </div>{/if}
      </div>
    {/if}
  {:else}<div class="empty">
      {filter === 'Changed' && !w.previous
        ? 'Run diagnostics twice to compare results.'
        : 'No checks in this filter.'}
    </div>{/each}
</section>

<style>
  .tabs {
    padding: 6px 20px 0;
  }
  .listrow .small {
    margin-top: 4px;
  }
  .guidance {
    background: #f8faff;
    padding: 16px 24px 20px 51px;
    font-size: 13px;
  }
  .guidance .listrow {
    border: 1px solid var(--line);
    border-radius: 8px;
    min-height: 40px;
    padding: 8px 12px;
  }
</style>
