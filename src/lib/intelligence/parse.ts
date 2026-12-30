import type { LogEntry, LogSource, LogSeverity } from '../types/index';

export const sourceName = {
  pan_gps: 'PanGPS',
  pan_gpa: 'PanGPA',
  pan_gp_hip: 'PanGPHip',
  windows_event: 'Windows',
  system: 'System',
};
export const logLimit = 5000;
export const bytesLimit = 8 * 1024 * 1024;
const date =
  /\b(?:(\d{1,2})\/(\d{1,2})\/(\d{4}|\d{2})|(\d{4})-(\d\d)-(\d\d))[ T](\d\d):(\d\d):(\d\d)(?:[:.,](\d{1,6}))?(Z|[+-]\d\d:\d\d)?\b/i;

function timestamp(line: string) {
  const m = date.exec(line);
  if (!m) return '';
  const [, mo, d, y, year, month, day, h, min, s, frac, zone] = m;
  const parts = [
    year ?? y.padStart(4, '20'),
    month ?? mo.padStart(2, '0'),
    day ?? d.padStart(2, '0'),
  ];
  const iso =
    parts.join('-') + 'T' + h + ':' + min + ':' + s + '.' + (frac ?? '').padEnd(3, '0').slice(0, 3);
  const time = Date.parse(iso + (zone ?? ''));
  return Number.isFinite(time) && new Date(iso + 'Z').toISOString().startsWith(iso)
    ? new Date(time).toISOString()
    : '';
}

export function parseLog(text: string, filename: string, fileIndex = 0) {
  if (text.includes('\0')) throw Error('Choose unpacked text logs in UTF-8 or UTF-16 LE.');
  const source: LogSource = /pangphip/i.test(filename)
    ? 'pan_gp_hip'
    : /pangpa/i.test(filename)
      ? 'pan_gpa'
      : /pangps/i.test(filename)
        ? 'pan_gps'
        : 'system';
  const logs: LogEntry[] = [];
  let count = 0,
    end = text.length;
  // Walk backward without splitting large dumps into millions of strings.
  while (end > 0 && logs.length < logLimit) {
    const start = text.lastIndexOf('\n', end - 1) + 1;
    const raw = text.slice(start, Math.min(start + 4096, end)).trim();
    end = start - 1;
    if (!raw) continue;
    count++;
    const sev = raw
      .match(/\b(error|warn(?:ing)?|critical|fatal|debug|info|dump|trace|notice)\b/i)?.[1]
      .toLowerCase();
    const severity: LogSeverity =
      sev === 'fatal' || sev === 'critical'
        ? 'critical'
        : sev?.startsWith('warn')
          ? 'warning'
          : sev === 'error'
            ? 'error'
            : sev === 'debug' || sev === 'dump' || sev === 'trace'
              ? 'debug'
              : !sev && /\b(failed|failure|denied|timed out)\b/i.test(raw)
                ? 'error'
                : 'info';
    const message = raw
      .replace(date, '')
      .replace(/^\s*\(?P\d+\s*-T\d+\)?\s*/i, '')
      .replace(
        /^\s*\[?(?:error|warn(?:ing)?|critical|fatal|debug|info|dump|trace|notice)\]?\s*(?:\(\s*\d+\))?[:\s-]*/i,
        '',
      )
      .trim();
    logs.push({
      id: 'file-' + fileIndex + '-' + count,
      timestamp: timestamp(raw),
      source,
      severity,
      message: message || raw,
      raw_line: raw,
      line_number: 0,
      metadata: { ip_addresses: [], error_codes: [], component: null, pid: null, tid: null },
    });
  }
  return logs.reverse();
}

export function chronological(entries: LogEntry[]) {
  return entries.sort((a, b) => a.timestamp.localeCompare(b.timestamp)).slice(-logLimit);
}

export async function importFiles(files: File[]) {
  if (!files.length || files.length > 8) throw Error('Select one to eight unpacked logs.');
  const logs: LogEntry[] = [];
  for (const [i, f] of files.entries()) {
    if (!/\.(?:txt|log|old|bak|log\.\d+)$/i.test(f.name))
      throw Error('Select .log, .txt, .old, .bak or numbered log files.');
    const header = new Uint8Array(await f.slice(0, 2).arrayBuffer());
    const utf16 = header[0] === 255 && header[1] === 254;
    const offset = Math.max(0, f.size - bytesLimit);
    const text = new TextDecoder(utf16 ? 'utf-16le' : 'utf-8').decode(
      await f.slice(offset).arrayBuffer(),
    );
    const rows = parseLog(offset ? text.slice(text.indexOf('\n') + 1) : text, f.name, i);
    logs.push(...rows);
    if (logs.length > logLimit) {
      logs.sort((a, b) => a.timestamp.localeCompare(b.timestamp));
      logs.splice(0, logs.length - logLimit);
    }
  }
  if (!logs.length) throw Error('No log entries were found.');
  return chronological(logs);
}
