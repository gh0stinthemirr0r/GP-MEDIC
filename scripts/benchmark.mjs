import { performance } from 'node:perf_hooks';
import { evaluate } from '../src/lib/intelligence/checks.ts';
import { correlate } from '../src/lib/intelligence/version.ts';
import { parseLog, chronological, logLimit } from '../src/lib/intelligence/parse.ts';
import catalog from '../src/lib/intelligence/catalog.json' with { type: 'json' };
import assert from 'node:assert/strict';

const lines = Array.from({ length: logLimit }, (_, i) => {
  const stamp = new Date(Date.UTC(2026, 9, 1) + i * 1000).toISOString();
  const message =
    i % 127 === 0
      ? 'Failed to apply domain exclusion after network change'
      : 'Read gateway configuration successfully. Processing connection state change for gateway in profile.';
  return '(P1234-T5678)Info( 532): ' + stamp + ' ' + message;
}).join('\n');

const times = [];
for (let round = 0; round < 11; round++) {
  const start = performance.now();
  const logs = chronological(parseLog(lines, 'PanGPS.log'));
  const parsed = performance.now();
  const checks = evaluate(null, logs);
  const leads = correlate(
    catalog,
    '6.3.3-711',
    logs.map((e) => e.message),
  );
  const finished = performance.now();
  assert.equal(logs.length, logLimit);
  assert.equal(checks[0].evidence.length, Math.ceil(logLimit / 127));
  assert.equal(leads.find((l) => l.issue.id === 'GPC-24835')?.index, 0);
  if (round) times.push([parsed - start, finished - parsed, finished - start]);
}
console.log(
  logLimit +
    ' synthetic events · ' +
    Buffer.byteLength(lines) +
    ' bytes · ' +
    catalog.length +
    ' release records',
);
console.table(
  ['parse and sort', 'evaluate and match', 'total'].map((operation, i) => {
    const sorted = times.map((row) => row[i]).sort((a, b) => a - b);
    return {
      operation,
      median_ms: ((sorted[4] + sorted[5]) / 2).toFixed(1),
      max_ms: sorted[9].toFixed(1),
    };
  }),
);
