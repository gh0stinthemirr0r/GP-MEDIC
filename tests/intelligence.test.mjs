import { test } from 'node:test';
import assert from 'node:assert/strict';
import catalog from '../src/lib/intelligence/catalog.json' with { type: 'json' };
import { parseVersion, relevance, correlate } from '../src/lib/intelligence/version.ts';
import { parseLog, chronological, importFiles } from '../src/lib/intelligence/parse.ts';
import { evaluate, summary } from '../src/lib/intelligence/checks.ts';
import { sampleData } from '../src/lib/intelligence/sample.ts';
import { report, textReport } from '../src/lib/intelligence/report.ts';
import { readFile } from 'node:fs/promises';

test('catalog has unique IDs, documented release scopes and useful playbooks', () => {
  assert.equal(new Set(catalog.map((i) => i.id)).size, catalog.length);
  assert.ok(catalog.length >= 50);
  for (const issue of catalog) {
    assert.match(issue.id, /^GPC-\d+$/);
    assert.ok(['known', 'fixed'].includes(issue.status));
    assert.equal(new URL(issue.url).hostname, 'docs.paloaltonetworks.com');
    assert.ok(
      issue.url.startsWith('https://docs.paloaltonetworks.com/globalprotect/release-notes/'),
    );
    assert.equal(parseVersion(issue.release)?.branch, issue.branch);
    for (const text of [
      issue.scope,
      issue.title,
      issue.verify,
      issue.symptoms,
      ...issue.tests,
      ...issue.resolution,
    ])
      assert.ok(text?.trim());
    assert.ok(issue.tests.length && issue.resolution.length);
  }
});
const domain = catalog.find((i) => i.id === 'GPC-24835');
test('known build aliases, numeric hotfix order and branch isolation', () => {
  assert.deepEqual(parseVersion('6.3.3-711'), parseVersion('6.3.3-h3'));
  assert.deepEqual(parseVersion('6.3.3.1205'), parseVersion('6.3.3-c1205'));
  assert.equal(parseVersion('6.2.8-c1088').hotfix, 19);
  assert.equal(relevance('6.3.3-9999', domain), 'unknown');
  assert.equal(relevance('6.3.3-h12', domain), 'fix published');
  assert.equal(relevance('6.3.3-h7', domain), 'fix published');
  assert.equal(relevance('6.3.3-h6', domain), 'before fix');
  assert.equal(relevance('6.2.8-h4', domain), 'different release');
  assert.equal(relevance(null, domain), 'unknown');
  assert.equal(parseVersion('6.3.3-h3-garbage'), null);
});
test('a known issue on one specific build is not projected onto a newer version', () => {
  const known = catalog.find((i) => i.id === 'GPC-28640');
  assert.equal(relevance('6.4.1', known), 'listed');
  assert.equal(relevance('6.4.1-h2', known), 'different release');
  assert.equal(relevance('6.4.0', known), 'different release');
});
test('correlation needs both text and build and links back to the event', () => {
  const lines = ['service started', 'FAILED TO APPLY DOMAIN EXCLUSION'];
  assert.equal(correlate([domain], '6.3.3-711', lines)[0].index, 1);
  for (const v of ['6.3.3-h7', '6.3.3-c1205', '6.3.3.9999', '6.2.8', null])
    assert.deepEqual(correlate([domain], v, lines), []);
  assert.deepEqual(correlate([domain], '6.3.3-711', ['regular keepalive']), []);
});
test('two PanGPS formats and ISO logs retain local ordering and source identity', () => {
  const a = parseLog(
    '(P123-T31)Debug( 532): 10/21/24 11:33:28:140 IPsec tunnel established',
    'PanGPS.log',
  );
  const b = parseLog(
    'P123-T31 10/21/2024 11:33:29:870 Error(42): invalid_server_cert',
    'PanGPA.log',
    1,
  );
  assert.equal(a[0].source, 'pan_gps');
  assert.equal(a[0].severity, 'debug');
  assert.equal(new Date(a[0].timestamp).getFullYear(), 2024);
  assert.equal(b[0].source, 'pan_gpa');
  assert.equal(b[0].severity, 'error');
  assert.equal(b[0].message, 'invalid_server_cert');
  assert.equal(chronological([...b, ...a])[1].id, b[0].id);
  const c = parseLog('2025-05-17T10:03:20.100-07:00 Warning HIP report failed', 'PanGPHip.log')[0];
  assert.equal(c.timestamp, '2025-05-17T17:03:20.100Z');
  assert.equal(c.source, 'pan_gp_hip');
  assert.equal(parseLog('2025-02-30 12:00:00 Error', 'unknown.txt')[0].timestamp, '');
});
test('imports are bounded, support UTF-16 LE and reject archives and binary files', async () => {
  const f = new File(
    [Buffer.from('\ufeff11/23/26 13:11:01:345 Error: DNS lookup failed', 'utf16le')],
    'PanGPS.log',
  );
  const rows = await importFiles([f]);
  assert.equal(rows[0].severity, 'error');
  const many = parseLog('hello\n'.repeat(9000) + 'last', 'PanGPA.log');
  assert.equal(many.length, 5000);
  assert.equal(many.at(-1).message, 'last');
  await assert.rejects(importFiles([new File(['a'], 'foo.zip')]));
  await assert.rejects(importFiles([new File(['\u0000'], 'foo.txt')]));
  await assert.rejects(importFiles([new File([], 'foo.log')]));
});
test('offline mode cannot imply a healthy service or connected endpoint', () => {
  const rows = evaluate(null, []);
  assert.equal(
    rows.every((c) => c.state === 'unknown'),
    true,
  );
  const events = parseLog(
    'Error: No such host is known\nError: invalid_server_cert\nError: Unable to connect to service',
    'PanGPA.log',
  );
  const checks = evaluate(null, events);
  assert.equal(summary(checks).warn, 3);
  assert.ok(!checks.some((c) => c.group === 'Endpoint'));
});
test('shareable reports use allowlisted fields, never raw data', () => {
  const { info, logs } = sampleData(Date.now());
  const checks = evaluate(info, logs);
  assert.deepEqual(summary(checks), { pass: 18, warn: 2, unknown: 0, fail: 0 });
  logs[0].message = 'username=secret-name token=secret-value';
  const data = report(
    'Live device',
    'private.example.com',
    checks,
    logs,
    [domain],
    info.captured_at,
  );
  for (const text of [JSON.stringify(data), textReport(data)]) {
    for (const hidden of [
      info.portal,
      info.gateway,
      info.vpn_ip,
      ...info.dns_servers,
      'secret-name',
      'secret-value',
      'private.example.com',
    ])
      assert.ok(!text.includes(hidden));
    assert.ok(text.includes('GP/MEDIC'));
    assert.ok(text.includes(domain.id));
  }
});

test('the field-guide fixture reproduces both warnings and the split routing lead', async () => {
  const files = await Promise.all(
    ['PanGPS.txt', 'PanGPA.txt'].map(
      async (name) =>
        new File([await readFile(new URL('./fixtures/' + name, import.meta.url))], name),
    ),
  );
  const logs = await importFiles(files);
  assert.equal(logs.length, 5);
  assert.equal(logs[0].source, 'pan_gpa');
  assert.equal(summary(evaluate(null, logs)).warn, 2);
  const matches = correlate(
    catalog,
    '6.3.3-711',
    logs.map((e) => e.message),
  );
  assert.equal(matches.length, 1);
  assert.equal(matches[0].issue.id, 'GPC-24835');
  assert.equal(logs[matches[0].index].source, 'pan_gps');
});

for (const [name, signal] of [
  ['Sign-in & SAML', 'MFA challenge timeout'],
  ['Service communication', 'Failed to connect to server at port:4767'],
  ['Portal access', 'Portal is unreachable'],
  ['Network performance', 'High latency'],
  ['Filtering platform', 'WFP provider failed'],
  ['Configuration retrieval', 'Tampered cached portal configuration'],
  ['Resume & pre-logon', 'Failed to resume'],
  ['Adapter setup', 'Virtual adapter was not set up correctly due to a delay'],
  ['Tunnel stability', 'IPsec keepalive timeout'],
  ['HIP submission', 'HIP collection failed'],
  ['Certificate validation', 'SSL handshake failed'],
  ['DNS resolution', 'getaddrinfo failed with error 11001'],
  ['Split routing', 'Failed to install route'],
]) {
  test('evidence maps back to the correct event for ' + name, () => {
    const logs = parseLog(
      'Debug: Ready\nError: ' + signal + '\nInfo: Waiting for user',
      'PanGPS.log',
    );
    const check = evaluate(null, logs).find((c) => c.name === name);
    assert.equal(check.state, 'warn');
    assert.deepEqual(check.evidence, [logs[1].id]);
  });
}

test('review progress distinguishes completed tests from a verified resolution', () => {
  const partial = { id: domain.id, steps: 2, total: 4, verified: false };
  const output = report(
    'Imported logs',
    '6.3.3-h3',
    [],
    [],
    [domain],
    '2026-08-05',
    [partial],
    true,
  );
  assert.match(textReport(output), /Recovery unverified/);
  assert.equal(output.manualVersion, true);
  assert.doesNotMatch(textReport(output), /confirmed by operator/);
});
