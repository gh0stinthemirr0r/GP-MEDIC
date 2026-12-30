<script lang="ts">
  import { appVersion } from '$lib/version';
  import BookOpen from '@lucide/svelte/icons/book-open';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import Database from '@lucide/svelte/icons/database';
  import FileText from '@lucide/svelte/icons/file-text';
  import Monitor from '@lucide/svelte/icons/monitor';
  import { type Workspace, issues } from '$lib/workspace.svelte';
  let { w }: { w: Workspace } = $props();
</script>

{#if w.page === 'Settings'}
  <div class="card">
    <div class="card-head"><h2>Workspace</h2></div>
    <button class="listrow" onclick={() => (w.modal = 'source')}
      ><Database /><span class="grow">Data source</span>{w.mode}<ChevronRight /></button
    >
    <button class="listrow" onclick={() => (w.modal = 'endpoint')}
      ><Monitor /><span class="grow">Device & log availability</span><ChevronRight /></button
    >
    <label class="listrow"
      ><input type="checkbox" bind:checked={w.compact} />Compact sidebar on desktop</label
    >
    {#if w.mode === 'Live device'}<label class="listrow"
        ><input
          type="checkbox"
          bind:checked={w.paused}
          onchange={() =>
            queueMicrotask(() => {
              if (!w.paused) void w.refresh(true);
            })}
        />Pause display updates</label
      >{/if}
  </div>
  <div class="card pad stack">
    <h2>Data handling</h2>
    <p>
      These settings apply to this window. Imported logs stay in memory until replaced or closed. No
      log content is uploaded by GP/MEDIC.
    </p>
    <p>
      Desktop sessions save local notes, selected evidence and recorded events in a per-user SQLite
      database. Delete finished sessions according to your retention policy. Full exports and traces
      may contain confidential details and must be stored separately.
    </p>
    <p>
      Network tests run only when selected. Check your organization's permissions before testing
      destinations, collecting traces or sharing reports.
    </p>
  </div>
{:else}
  <section class="card pad stack">
    <h2 class="row">
      <img width="30" src="/mark.svg" alt="" />GP/MEDIC <span class="pill">v{appVersion}</span>
    </h2>
    <p>
      Windows troubleshooting for Palo Alto Networks GlobalProtect. Independent utility by Aaron
      Stovall, MIT licensed.
    </p>
    <h3>Collect evidence for a connection attempt</h3>
    <ol>
      <li>
        Record the time, Windows release, exact GlobalProtect build and whether the issue follows
        sleep, a network change or an upgrade.
      </li>
      <li>
        In GlobalProtect, open Settings → Troubleshooting. Reproduce the issue once and choose
        Collect Logs. Follow your support team's guidance for temporary debug logging and restore
        the prior level afterward.
      </li>
      <li>
        Unpack the archive locally. Import the service (PanGPS), user agent (PanGPA) and posture
        (PanGPHip) logs from the same endpoint.
      </li>
      <li>
        Open each diagnostic warning to inspect evidence. Check matching release notes and confirm
        the stated prerequisites. Run approved tests on a live endpoint when needed.
      </li>
      <li>
        Repeat the same action after an approved correction. Compare new events and share a reviewed
        diagnostic summary with support.
      </li>
    </ol>
    <div class="row wrap">
      <button class="btn" onclick={() => (w.modal = 'source')}><FileText />Import logs</button
      ><button class="btn" onclick={() => w.navigate('Issue library')}
        ><BookOpen />{issues.length} release records</button
      >
    </div>
  </section>
  <div class="card pad stack">
    <h2>Keyboard shortcuts</h2>
    <dl class="facts">
      <dt>Search</dt>
      <dd>Ctrl K</dd>
      <dt>Sidebar pages</dt>
      <dd>Ctrl 1 – 9</dd>
      <dt>Diagnostics</dt>
      <dd>Ctrl D</dd>
      <dt>Log explorer</dt>
      <dd>Ctrl L</dd>
      <dt>Sessions</dt>
      <dd>Ctrl N</dd>
      <dt>Refresh live data</dt>
      <dd>F5</dd>
      <dt>Close dialog</dt>
      <dd>Esc</dd>
    </dl>
  </div>
{/if}
