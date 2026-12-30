<script lang="ts">
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import { type Workspace, issues } from '$lib/workspace.svelte';
  import { parseVersion, relevance, type Issue } from '$lib/intelligence/version';
  let { w }: { w: Workspace } = $props();
  let search = $state(''),
    branch = $state(''),
    category = $state(''),
    scope = $state('all');
  let build = $derived(parseVersion(w.version));
  function matches(item: Issue) {
    const relation = relevance(w.version, item);
    return (
      (!branch || item.branch === branch) &&
      (!category || category === item.category) &&
      (scope === 'all' ||
        (scope === 'build'
          ? relation === 'listed' || relation === 'before fix'
          : item.status === scope)) &&
      (
        item.id +
        ' ' +
        item.title +
        ' ' +
        item.release +
        ' ' +
        item.scope +
        ' ' +
        item.symptoms +
        ' ' +
        item.signals.join(' ')
      )
        .toLowerCase()
        .includes(search.trim().toLowerCase())
    );
  }
  const filtered = $derived(issues.filter(matches));
</script>

<div class="card pad stack">
  <div class="row between wrap">
    <div class="grow">
      <h2>GlobalProtect for Windows</h2>
      <p class="small">
        {issues.length} issue records · {new Set(issues.map((i) => i.release)).size} documented releases
      </p>
    </div>
    <label
      >Compare a build<input
        placeholder={w.info?.gp_version || '6.3.3-h3'}
        bind:value={w.override}
      /></label
    >
  </div>
  {#if !build || build.hotfix === null}<p class="notice">
      Enter a published maintenance version or recognized build number to compare. Unmapped builds
      cannot identify the exact hotfix.
    </p>
  {:else}<p class="small">
      Comparing {build.base}{build.hotfix ? '-h' + build.hotfix : ''}. Build leads include issues
      listed for this release and fixes published later on its branch. A later fix does not
      establish when a defect began.
    </p>{/if}
  <div class="row wrap gap">
    <input
      aria-label="Filter issues"
      class="grow"
      type="search"
      placeholder="Search symptoms or GPC ID"
      bind:value={search}
    />
    <select aria-label="Release series" bind:value={branch}
      ><option value="">All versions</option
      >{#each [...new Set(issues.map((i) => i.branch))] as b}<option value={b}>{b}.x</option
        >{/each}</select
    >
    <select aria-label="Category" bind:value={category}
      ><option value="">All categories</option
      >{#each [...new Set(issues.map((i) => i.category))].sort() as c}<option>{c}</option
        >{/each}</select
    >
    <select aria-label="Publication status" bind:value={scope}
      ><option value="all">All records</option><option value="known">Known issues</option><option
        value="fixed">Addressed issues</option
      ><option value="build">Build leads</option></select
    >
  </div>
</div>
<section class="card">
  <div class="card-head">
    <h2>{filtered.length} {filtered.length === 1 ? 'issue' : 'issues'}</h2>
    <button
      class="link"
      onclick={() => {
        branch = category = search = '';
        scope = 'all';
      }}>Clear filters</button
    >
  </div>
  {#each filtered as item}
    <button class="listrow" onclick={() => w.showIssue(item)}>
      <div class="grow">
        <strong>{item.title}</strong>
        <div class="small">{item.id} · {item.category}</div>
      </div>
      {#if w.review.some((r) => r.id === item.id)}<span class="pill blue">In review</span>{/if}<span
        class={'pill ' + (item.status === 'fixed' ? 'good' : 'warn')}
        >{item.status === 'fixed' ? 'Fixed' : 'Known'} · {item.release}</span
      ><ChevronRight />
    </button>
  {:else}<div class="empty">No issue records match these criteria.</div>{/each}
</section>

<style>
  input.grow {
    min-width: 180px;
  }
  .listrow strong {
    font-weight: 580;
  }
  .listrow .small {
    margin-top: 4px;
  }
</style>
