import { isTauri } from '@tauri-apps/api/core';
import type { GpConnectionInfo, LogEntry, SystemInfo } from './types';
import type { LatencyResult } from './types/diagnostics';
import type { MonitoringSessionInfo, Session, SessionAttachment } from './types/session';
import type { UnlistenFn } from '@tauri-apps/api/event';
import * as api from './utils/tauri';
import { evaluate, summary, type Check } from './intelligence/checks';
import { correlate, type Issue } from './intelligence/version';
import catalog from './intelligence/catalog.json';
import { chronological, importFiles } from './intelligence/parse';
import { report } from './intelligence/report';
import { sampleData } from './intelligence/sample';
import { Toolbox } from './tools.svelte';

export type Page =
  | 'Overview'
  | 'Diagnostics'
  | 'Log explorer'
  | 'Sessions'
  | 'Issue library'
  | 'Network tools'
  | 'Analysis'
  | 'Settings'
  | 'Help';
export type Mode = 'Sample data' | 'Live device' | 'Imported logs';
export const issues = catalog as Issue[];
export const time = (stamp: string) =>
  stamp ? new Date(stamp).toLocaleTimeString('en-GB', { hour12: false }) : 'No time';
export const dateTime = (stamp: string) =>
  stamp ? new Date(stamp).toLocaleString() : 'Time unavailable';

export class Workspace {
  native = isTauri();
  page = $state<Page>('Overview');
  mode = $state<Mode>(this.native ? 'Live device' : 'Sample data');
  info = $state.raw<GpConnectionInfo | null>(null);
  system = $state.raw<SystemInfo | null>(null);
  logs = $state.raw<LogEntry[]>([]);
  latency = $state.raw<LatencyResult | null>(null);
  tools = $state.raw(new Toolbox());
  active = $state.raw<MonitoringSessionInfo | null>(null);
  temporary = $state.raw<Session[]>([]);
  attachments = $state.raw<SessionAttachment[]>([]);
  override = $state('');
  version = $derived(this.override.trim() || this.info?.gp_version || null);
  checks = $derived(evaluate(this.info, this.logs));
  counts = $derived(summary(this.checks));
  leads = $derived(
    correlate(
      issues,
      this.version,
      this.logs.map((l) => l.message),
    ),
  );
  progress = $state<Record<string, boolean[]>>({});
  review = $derived(
    issues
      .filter((i) => this.progress[i.id]?.some(Boolean))
      .map((i) => ({
        id: i.id,
        steps: this.progress[i.id].filter(Boolean).length,
        total: i.tests.length + i.resolution.length + 1,
        verified: this.progress[i.id][i.tests.length + i.resolution.length] === true,
      })),
  );
  captured = $state(new Date().toISOString());
  previous = $state.raw<Check[] | null>(null);
  lastRun = $state('');
  modal = $state<'' | 'source' | 'endpoint' | 'search' | 'report' | 'issue' | 'event'>('');
  issue = $state.raw<Issue | null>(null);
  event = $state.raw<LogEntry | null>(null);
  error = $state('');
  status = $state('');
  busy = $state(false);
  paused = $state(false);
  compact = $state(false);
  report = $derived(
    report(
      this.mode,
      this.version,
      this.checks,
      this.logs,
      this.leads.map((l) => l.issue),
      this.captured,
      this.review,
      !!this.override.trim(),
    ),
  );
  private epoch = 0;
  private pending: LogEntry[] = [];
  private windowsEvents: LogEntry[] = [];
  includeWindows(events: LogEntry[]) {
    const old = new Set(this.windowsEvents.map((e) => e.id));
    this.windowsEvents = events;
    this.logs = chronological([...this.logs.filter((e) => !old.has(e.id)), ...events]);
  }
  private toast?: ReturnType<typeof setTimeout>;
  private fetching = false;
  private previousScan: Check[] | null = null;

  constructor() {
    if (!this.native) this.sample();
  }

  navigate(page: Page) {
    this.modal = '';
    this.page = page;
  }
  showIssue(issue: Issue) {
    this.progress[issue.id] ??= Array(issue.tests.length + issue.resolution.length + 1).fill(false);
    this.issue = issue;
    this.modal = 'issue';
  }
  showEvent(event: LogEntry) {
    this.event = event;
    this.modal = 'event';
  }
  notify(message: string) {
    this.status = message;
    clearTimeout(this.toast);
    this.toast = setTimeout(() => (this.status = ''), 4500);
  }
  private reset(mode: Mode) {
    this.progress = {};
    this.windowsEvents = [];
    this.epoch++;
    this.mode = mode;
    this.logs = [];
    this.system = null;
    this.info = null;
    this.pending = [];
    this.override = '';
    this.latency = null;
    this.tools = new Toolbox();
    this.previous = this.previousScan = null;
    this.lastRun = '';
    this.error = '';
    this.captured = new Date().toISOString();
    this.event = null;
    this.issue = null;
    this.paused = false;
    this.navigate('Overview');
  }
  sample() {
    this.reset('Sample data');
    const { info, system, logs } = sampleData(Date.now());
    this.info = info;
    this.system = system;
    this.logs = logs;
  }
  async import(files: File[], version: string) {
    this.busy = true;
    this.error = '';
    try {
      const logs = await importFiles(files);
      this.reset('Imported logs');
      this.override = version.trim();
      this.logs = logs;
      this.navigate('Diagnostics');
      this.notify('Loaded ' + logs.length.toLocaleString() + ' events locally.');
    } catch (e) {
      this.error = String(e);
    } finally {
      this.busy = false;
    }
  }
  async live() {
    if (!this.native) return;
    this.reset('Live device');
    await this.refresh(true);
  }
  async refresh(full = false) {
    if (this.mode !== 'Live device' || this.paused || (!full && this.fetching)) return;
    const ticket = this.epoch;
    this.fetching = true;
    try {
      const [info, logs, system, active] = await Promise.all([
        api.getGpInfo(),
        full ? api.getRecentLogs(5000) : null,
        full ? api.getSystemInfo() : null,
        api.getMonitoringStatus(),
      ]);
      if (ticket !== this.epoch || this.paused) return;
      this.info = info;
      this.active = active;
      if (system) this.system = system;
      if (logs) this.logs = chronological([...logs.reverse(), ...this.windowsEvents]);
      this.captured = info.captured_at;
      if (this.error.startsWith('Live update')) this.error = '';
    } catch (e) {
      if (ticket === this.epoch)
        this.error = 'Live update failed. Last readings may be stale. ' + String(e);
    } finally {
      this.fetching = false;
    }
  }
  async scan() {
    if (this.busy) return;
    this.busy = true;
    this.error = '';
    try {
      await this.refresh(true);
      if (this.error) return;
      this.previous = this.previousScan;
      this.previousScan = evaluate(this.info, this.logs);
      this.lastRun = new Date().toISOString();
      this.navigate('Diagnostics');
      this.notify(
        'Reviewed ' +
          this.checks.length +
          ' checks against ' +
          this.logs.length.toLocaleString() +
          ' events.',
      );
    } finally {
      this.busy = false;
    }
  }
  mount() {
    const off: UnlistenFn[] = [];
    let disposed = false;
    const register = (p: Promise<UnlistenFn>) =>
      p.then((fn) => (disposed ? fn() : off.push(fn))).catch((e) => (this.error = String(e)));
    const push = (batch: LogEntry[]) => {
      if (this.mode === 'Live device' && !this.paused) {
        this.pending.push(...batch);
        if (this.pending.length > 5000) this.pending = this.pending.slice(-5000);
      }
    };
    if (this.native) {
      register(api.onLogBatch(push));
      register(api.onLogEntry((e) => push([e])));
      register(
        api.onConnectionStateChange((c) => {
          if (this.mode === 'Live device' && !this.paused) {
            this.info = c.info;
            this.captured = c.timestamp;
          }
        }),
      );
      void this.refresh(true);
    }
    const flush = setInterval(() => {
      if (this.pending.length && this.mode === 'Live device' && !this.paused) {
        const map = new Map(this.logs.map((l) => [l.id, l]));
        for (const entry of this.pending) map.set(entry.id, entry);
        this.pending = [];
        this.logs = chronological([...map.values()]);
      }
    }, 800);
    const poll = setInterval(() => {
      if (!document.hidden) void this.refresh();
    }, 5000);
    return () => {
      disposed = true;
      this.epoch++;
      off.forEach((f) => f());
      clearTimeout(this.toast);
      clearInterval(flush);
      clearInterval(poll);
    };
  }
}
