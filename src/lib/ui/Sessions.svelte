<script lang="ts">
  import { onMount } from 'svelte';
  import ArrowLeft from '@lucide/svelte/icons/arrow-left';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import Plus from '@lucide/svelte/icons/plus';
  import Trash2 from '@lucide/svelte/icons/trash-2';
  import Download from '@lucide/svelte/icons/download';
  import Paperclip from '@lucide/svelte/icons/paperclip';
  import Radio from '@lucide/svelte/icons/radio';
  import Square from '@lucide/svelte/icons/square';
  import type {
    SessionDisconnectAnalysis,
    Session,
    SessionAttachment,
    SessionPriority,
    StateTransitionRecord,
  } from '$lib/types/session';
  import * as api from '$lib/utils/tauri';
  import { save } from '@tauri-apps/plugin-dialog';
  import { type Workspace, dateTime } from '$lib/workspace.svelte';
  import Modal from './Modal.svelte';
  let { w }: { w: Workspace } = $props();
  let analysis = $state.raw<SessionDisconnectAnalysis | null>(null);
  let all = $state.raw<Session[]>([]),
    events = $state.raw<SessionAttachment[]>([]),
    changes = $state.raw<StateTransitionRecord[]>([]);
  let id = $state(''),
    q = $state(''),
    name = $state(''),
    ticket = $state(''),
    description = $state(''),
    user = $state(''),
    note = $state('');
  let priority = $state<SessionPriority>('medium'),
    modal = $state(''),
    error = $state(''),
    busy = $state(false),
    format = $state('json');
  let selected = $derived(all.find((s) => s.id === id)),
    recording = $derived(w.active?.session_id === id);
  function selectSession(next: string) {
    // Never render evidence or a pending note under a different ticket,
    // even if the next database request fails.
    events = [];
    changes = [];
    analysis = null;
    note = '';
    id = next;
  }
  async function reload() {
    all = w.native ? await api.listSessions() : w.temporary;
    if (w.native) w.active = await api.getMonitoringStatus();
    if (id && !selected) selectSession('');
    if (id) {
      events = w.native
        ? await api.getSessionEvents(id)
        : w.attachments.filter((e) => e.session_id === id);
      changes = w.native ? await api.getSessionStateTransitions(id) : [];
      analysis = null;
      if (
        w.native &&
        (changes.length ||
          events.some((e) => e.attachment_type === 'monitoring_summary') ||
          recording)
      )
        analysis = await api.getSessionDisconnectAnalysis(id);
    }
  }
  async function perform(action: () => Promise<void>) {
    if (busy) return;
    busy = true;
    error = '';
    try {
      await action();
      modal = '';
      await reload();
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
  onMount(() => {
    void perform(async () => {
      selectSession(w.active?.session_id || '');
    });
  });
  function create() {
    void perform(async () => {
      if (!name.trim()) throw Error('Enter a session name.');
      if (w.native)
        selectSession((
          await api.createSession(
            name.trim(),
            ticket || null,
            user || null,
            description || null,
            priority,
          )
        ).id);
      else {
        const stamp = new Date().toISOString();
        selectSession(crypto.randomUUID());
        w.temporary = [
          {
            id,
            name: name.trim(),
            ticket_id: ticket,
            affected_user: user,
            description,
            priority,
            created_at: stamp,
            updated_at: stamp,
            status: 'created',
            tags: [],
          },
          ...w.temporary,
        ];
      }
      name = ticket = description = user = q = '';
      priority = 'medium';
    });
  }
  function attach(type: 'note' | 'diagnostic_snapshot') {
    void perform(async () => {
      const data = type === 'note' ? note.trim() : w.report;
      if (w.native) await api.attachToSession(id, type, data);
      else {
        const timestamp = new Date().toISOString();
        w.attachments = [
          ...w.attachments,
          {
            id: crypto.randomUUID(),
            session_id: id,
            attachment_type: type,
            data,
            timestamp,
            notes: null,
          },
        ];
        if (selected) w.temporary = [{ ...selected, updated_at: timestamp }, ...w.temporary.filter((s) => s.id !== id)];
      }
      if (type === 'note') note = '';
    });
  }
  async function remove() {
    if (w.native) await api.deleteSession(id);
    else {
      w.temporary = w.temporary.filter((s) => s.id !== id);
      w.attachments = w.attachments.filter((e) => e.session_id !== id);
    }
    selectSession('');
  }
  async function download() {
    if (!selected) return;
    const ext = format === 'text' ? 'txt' : format;
    const filename = 'GP-Medic-session-' + id.slice(0, 8) + '.' + ext;
    if (w.native) {
      const path = await save({
        defaultPath: filename,
        filters: [{ name: ext.toUpperCase(), extensions: [ext] }],
      });
      if (!path) return;
      await api.exportSession(id, format, path);
    } else {
      const file = new Blob(
        [JSON.stringify({ application: 'GP/MEDIC', session: selected, events }, null, 2)],
        { type: 'application/json' },
      );
      const a = document.createElement('a');
      a.href = URL.createObjectURL(file);
      a.download = filename;
      a.click();
      setTimeout(() => URL.revokeObjectURL(a.href), 2000);
    }
    w.notify('Session exported.');
  }
  const close = () => {
    if (!busy) {
      modal = '';
      error = '';
    }
  };
</script>

{#if !w.native}<div class="notice">
    Browser sessions stay in memory until the page closes. Export a copy to keep your work. Live
    recording is available in the Windows app.
  </div>{/if}
{#if error && !modal}<div class="notice fail">{error}</div>{/if}
{#if !selected}
  <div class="row wrap between">
    <input
      type="search"
      placeholder="Find a session or ticket"
      aria-label="Search sessions"
      bind:value={q}
    />
    <button class="btn primary" disabled={busy} onclick={() => (modal = 'create')}
      ><Plus />New session</button
    >
  </div>
  <div class="card">
    {#each all.filter((s) => (s.name + ' ' + (s.ticket_id ?? ''))
        .toLowerCase()
        .includes(q.toLowerCase())) as s}
      <button
        class="listrow"
        disabled={busy}
        onclick={() =>
          perform(async () => {
            selectSession(s.id);
          })}
      >
        <div class="grow">
          <h3 class="break">{s.name}</h3>
          <span class="small"
            >{s.ticket_id || 'No ticket'} · {s.priority} priority · {dateTime(s.updated_at)}</span
          >
        </div>
        <span class="pill">{s.status}</span><ChevronRight />
      </button>
    {:else}<div class="empty">
        <h3>{all.length ? 'No matching sessions' : 'No sessions yet'}</h3>
        Group diagnostic summaries, observations and follow-up work under a ticket.
      </div>{/each}
  </div>
{:else}
  <div class="row between wrap">
    <button
      class="link"
      disabled={busy}
      onclick={() => {
        selectSession('');
        error = '';
      }}><ArrowLeft />All sessions</button
    >
    <div class="row gap wrap">
      <button class="btn" disabled={busy} onclick={() => (modal = 'export')}
        ><Download />Export session</button
      >
      <button
        class="icon fail"
        aria-label="Delete session"
        disabled={busy || recording || selected.status === 'monitoring'}
        onclick={() => (modal = 'delete')}><Trash2 /></button
      >
    </div>
  </div>
  <div class="card pad stack">
    <div class="row wrap between">
      <div class="grow">
        <h2 class="break">{selected.name}</h2>
        <span class="small"
          >{selected.ticket_id || 'No ticket'} · {selected.priority} priority · {selected.status}</span
        >
      </div>
      {#if recording}
        <button
          class="btn danger"
          disabled={busy}
          onclick={() =>
            perform(async () => {
              await api.stopMonitoring();
              w.active = null;
            })}><Square />Stop recording</button
        >
      {:else if w.mode === 'Live device' && !w.active && ['created', 'active', 'paused'].includes(selected.status)}
        <button class="btn" disabled={busy} onclick={() => (modal = 'record')}
          ><Radio />Start recording</button
        >
      {/if}
    </div>
    {#if selected.affected_user}<small>Affected user · {selected.affected_user}</small>{/if}
    {#if selected.description}<p class="break">{selected.description}</p>{/if}
    <label
      >Investigation note<textarea
        rows="3"
        placeholder="What happened, what changed, and how did you verify recovery?"
        maxlength="5000"
        disabled={busy}
        bind:value={note}
      ></textarea></label
    >
    <div class="row between wrap">
      <button class="btn" disabled={busy} onclick={() => attach('diagnostic_snapshot')}
        ><Paperclip />Attach summary · {w.mode}</button
      >
      <button class="btn primary" disabled={!note.trim() || busy} onclick={() => attach('note')}
        >Save note</button
      >
    </div>
  </div>
  <div class="card">
    <div class="card-head">
      <h2>Session history</h2>
      <button class="link" disabled={busy} onclick={() => perform(async () => {})}>Refresh</button>
    </div>
    {#if analysis}<details class="pad rule" open>
        <summary
          >{analysis.stats.total_disconnects} disconnects · {analysis.analyzed_log_count} recorded events
          analyzed</summary
        >{#if analysis.truncated}<div class="notice warn">
            Analysis uses up to the most recent 2,000 events and transitions. Earlier evidence is
            retained locally.
          </div>{/if}
        <p class="small">
          Possible causes based on nearby events. Verify each with gateway evidence.
        </p>
        {#each analysis.events.slice(-20).reverse() as item}<div class="inset break">
            <h3>{item.cause} · {dateTime(item.timestamp)}</h3>
            <p>{item.description}</p>
          </div>{/each}
      </details>{/if}
    {#each events.slice().reverse() as event}
      <details class="pad rule" open={event.attachment_type === 'note'}>
        <summary>{event.attachment_type.replaceAll('_', ' ')} · {dateTime(event.timestamp)}</summary
        >
        <pre>{typeof event.data === 'string'
            ? event.data
            : JSON.stringify(event.data, null, 2)}</pre>
      </details>
    {:else}<div class="empty">
        Attach a diagnostic summary or save a note to get started.
      </div>{/each}
    {#if changes.length}<details class="pad rule">
        <summary>{changes.length} recent state changes</summary>
        <pre>{JSON.stringify(changes, null, 2)}</pre>
      </details>{/if}
  </div>
{/if}
{#if modal}
  <Modal
    title={modal === 'create'
      ? 'New session'
      : modal === 'delete'
        ? 'Delete session?'
        : modal === 'record'
          ? 'Record live events?'
          : 'Export session'}
    {close}
  >
    {#if modal === 'create'}
      <form
        class="stack"
        onsubmit={(e) => {
          e.preventDefault();
          create();
        }}
      >
        <label
          >Session name<input
            required
            maxlength="160"
            bind:value={name}
            placeholder="VPN reconnect after sleep"
          /></label
        >
        <div class="grid">
          <label>Ticket ID<input maxlength="80" bind:value={ticket} /></label><label
            >Priority<select bind:value={priority}
              >{#each ['low', 'medium', 'high', 'critical'] as level}<option>{level}</option
                >{/each}</select
            ></label
          >
        </div>
        <label>Affected user (optional)<input maxlength="120" bind:value={user} /></label>
        <label
          >Description<textarea rows="2" maxlength="2000" bind:value={description}
          ></textarea></label
        >
        <button class="btn primary" disabled={busy || !name.trim()}>Create session</button>
      </form>
    {:else if modal === 'delete'}
      <p>
        Deleting “{selected?.name}” removes all associated notes and recorded evidence from this
        app. This cannot be undone.
      </p>
      <button class="btn danger" disabled={busy} onclick={() => perform(remove)}
        >Delete permanently</button
      >
    {:else if modal === 'record'}
      <p>
        This saves raw GlobalProtect log events and state changes locally until stopped. The data
        may include account and network identifiers. Each session supports one recording. Confirm
        authorization first.
      </p>
      <button
        class="btn primary"
        disabled={busy}
        onclick={() => perform(() => api.startMonitoring(id))}>Start recording</button
      >
    {:else}
      <p>
        Includes session fields, notes, and attachments that may contain sensitive information.
        Handle according to policy.
      </p>
      {#if format === 'pdf' || format === 'xlsx'}<p class="small">Large attachments can be shortened in this format. Choose JSON for complete attachment data.</p>{/if}
      {#if w.native}<label
          >Format<select bind:value={format}
            >{#each ['json', 'pdf', 'xlsx', 'html', 'text'] as f}<option value={f}
                >{f.toUpperCase()}</option
              >{/each}</select
          ></label
        >{/if}
      <button class="btn primary" disabled={busy} onclick={() => perform(download)}
        >Save {format.toUpperCase()} file</button
      >
    {/if}
    {#if error}<p class="fail">{error}</p>{/if}
  </Modal>
{/if}
