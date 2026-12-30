import type { Check } from './checks';
import type { Issue } from './version';
import type { LogEntry } from '../types/index';

// Allowlist fields so an unrecognized sensitive value in a log, hostname or probe
// cannot leak through pattern-based redaction.
export function report(
  mode: string,
  version: string | null,
  checks: Check[],
  logs: LogEntry[],
  leads: Issue[],
  captured: string,
  review: { id: string; steps: number; total: number; verified: boolean }[] = [],
  manual = false,
) {
  return {
    application: 'GP/MEDIC',
    schema: 2,
    source: mode,
    captured,
    review,
    manualVersion: manual,
    version:
      version && /^v?\d{1,2}\.\d{1,2}\.\d{1,3}(?:-[hc]?\d{1,6}|\.\d{1,6})?$/i.test(version)
        ? version
        : null,
    eventCounts: logs.reduce(
      (counts, e) => {
        counts[e.severity] = (counts[e.severity] ?? 0) + 1;
        return counts;
      },
      {} as Record<string, number>,
    ),
    checks: checks.map((c) => ({
      check: c.name,
      result: c.state,
      events: c.evidence.length,
      ...(c.state === 'fail' || c.state === 'warn' ? { nextStep: c.advice } : {}),
    })),
    releaseLeads: leads.map(({ id, title, status, release, url, verify }) => ({
      id,
      title,
      status,
      release,
      url,
      verify,
    })),
    notice:
      'Version and symptom matches require verification. Raw logs, device identifiers, network addresses and notes are excluded.',
  };
}

export function textReport(data: ReturnType<typeof report>) {
  return [
    'GP/MEDIC   |   Diagnostic summary',
    data.captured + '   ·   ' + data.source,
    'GlobalProtect ' +
      (data.version || 'build unknown') +
      (data.manualVersion ? ' (entered manually)' : ''),
    data.notice,
    '',
    ...data.checks.map(
      (c) =>
        c.result.toUpperCase().padEnd(9) +
        ' ' +
        c.check +
        (c.events ? ' (' + c.events + ' events)' : '') +
        (c.nextStep ? '\n          ' + c.nextStep : ''),
    ),
    '',
    ...data.review.map(
      (r) =>
        r.id +
        ' · ' +
        r.steps +
        '/' +
        r.total +
        ' steps · ' +
        (r.verified ? 'Recovery confirmed by operator' : 'Recovery unverified'),
    ),
    'Release leads',
    ...data.releaseLeads.map((l) =>
      [l.id + '  ' + l.title, l.status + ' in ' + l.release, l.verify, l.url].join('\n'),
    ),
  ].join('\n');
}
