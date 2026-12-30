import { test, expect } from '@playwright/test';
import pkg from '../package.json' with { type: 'json' };
const { version } = pkg;

const button = (root, name) => root.getByRole('button', { name, exact: true });
const choose = async (page, name) => {
  await button(page, name).click();
  await expect(page.getByRole('heading', { name, exact: true })).toBeVisible();
};
const run = (page) => button(page, 'Run test').click();
const calls = (page, name) =>
  page.evaluate((cmd) => window.qa.calls.filter((c) => c.cmd === cmd).map((c) => c.args), name);
const fail = (page, name, error = '') =>
  page.evaluate(
    ([cmd, msg]) => {
      window.qa.fail[cmd] = msg;
    },
    [name, error],
  );
const destination = (page) => page.getByPlaceholder('vpn.example.com');
const consent = (page) => page.getByRole('checkbox', { name: /approval to capture/ });

// The entire Windows bridge is local to the test. Routines never leave the
// browser, open a real save dialog, or interact with a system trace.
async function desktop(page, baseURL) {
  const origin = new URL(baseURL).origin;
  await page.route('**/*', (route) =>
    new URL(route.request().url()).origin === origin ? route.continue() : route.abort(),
  );
  await page.addInitScript(() => {
    const timestamp = new Date().toISOString();
    const ip = '192.0.2.8',
      dns = '192.0.2.53',
      name = 'Ethernet 7';
    const tunnel = { name, is_up: true, ip_addresses: [ip], dns_servers: [dns, dns] };
    const context = { timestamp, vpn_context: 'on_vpn' };
    const clear = { warnings: [] };
    const proxy = { proxy_server: null, bypass_list: null, pac_url: null, auto_detect: false };
    const route = {
      destination: '10.0.0.0',
      netmask: '255.0.0.0',
      gateway: '0.0.0.0',
      interface_addr: ip,
      interface_name: name,
      metric: 2,
      is_gp_route: true,
    };
    const replies = {
      get_monitoring_status: null,
      get_recent_logs: [],
      get_system_info: {
        hostname: 'QA-TOOLS',
        os_version: 'Windows 11',
        cpu_count: 4,
        total_memory_mb: 8192,
      },
      get_gp_info: {
        state: 'connected',
        portal: 'https://portal.test:443/ssl-vpn',
        gateway: 'gateway.test:443',
        gp_version: '6.3.3-711',
        vpn_ip: ip,
        service_running: true,
        agent_running: true,
        tunnel_interface: name,
        known_gateways: [],
        dns_servers: [dns],
        dns_suffixes: [],
        captured_at: timestamp,
        detection_details: {
          detection_method: 'corroborated',
          registry_is_connected: true,
          pangp_adapter_active: true,
          pangp_adapter_ip: ip,
        },
      },
      get_network_adapters: [tunnel],
      validate_cert: {
        ...clear,
        target: 'portal.test',
        port: 443,
        chain: [{ days_until_expiry: 53, is_expired: false }],
        chain_valid: true,
        hostname_match: true,
        tls_version: 'TLS 1.3',
        revocation_checked: false,
        status: 'pass',
        timestamp,
      },
      run_mtu_discovery: {
        target: 'portal.test',
        interface_name: name,
        discovered_mtu: 1392,
        system_mtu: 1400,
        fragmentation_detected: true,
        recommended_mtu: 1392,
        status: 'warning',
        test_log: [{ size: 1392, success: true, latency_ms: 2 }],
        timestamp,
      },
      capture_routes: {
        ...context,
        routes: [route],
        gp_route_count: 1,
        system_route_count: 0,
        default_gateway: null,
        vpn_gateway: ip,
        conflicts: [],
      },
      inspect_pangp_adapter: {
        ...clear,
        found: true,
        name,
        description: 'PANGP',
        status: 'Up',
        ip_addresses: [ip],
        mtu: 1400,
      },
      detect_proxy: {
        ...clear,
        winhttp: proxy,
        wininet: { ...proxy, enabled: false },
        env_vars: { http_proxy: null, https_proxy: null, no_proxy: null },
      },
      scan_firewall: {
        ...clear,
        gp_rules: [],
        blocking_rules: [],
        esp_allowed: false,
        udp_4501_allowed: false,
        tcp_443_allowed: false,
      },
      analyze_wfp: {
        ...clear,
        timestamp,
        total_filters: 325,
        gp_filters: [],
        blocking_filters: [],
      },
      check_nic_power: [
        {
          adapter_name: name,
          allow_power_off: true,
          allow_wake: false,
          allow_magic_packet_wake: false,
          is_gp_adapter: false,
          warning: 'Check adapter sleep behavior',
        },
      ],
      detect_credential_guard: {
        ...clear,
        credential_guard_enabled: true,
        device_guard_enabled: true,
        virtualization_based_security: true,
        windows_hello_configured: true,
      },
      check_clock_skew: {
        ...clear,
        local_time: timestamp,
        ntp_time: timestamp,
        skew_seconds: 0.005,
        skew_acceptable: true,
        ntp_server: 'clock.test',
        domain_controller_time: null,
        dc_skew_seconds: null,
      },
      detect_competing_vpns: { ...clear, detected: [] },
      get_gp_config_files: [
        {
          name: 'PanPortalCfg.dat',
          path: 'C:\\GP\\PanPortalCfg.dat',
          exists: true,
          size_bytes: 1234,
          last_modified: timestamp,
        },
      ],
      get_connect_method: 'pre_logon',
    };
    const trace = 'C:\\Temp\\gp-medic-captures\\GP-Medic-a8904705-2497-48e3-8fde-4ce53f694ae8.etl';
    const qa = (window.qa = {
      calls: [],
      fail: {},
      replies,
      active: false,
      cancel: false,
      hold: '',
      loss: false,
      mismatch: false,
    });
    let id = 0;
    window.isTauri = true;
    window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
    window.__TAURI_INTERNALS__ = {
      transformCallback() {
        return ++id;
      },
      async invoke(cmd, args) {
        if (cmd === 'plugin:event|listen') return args.handler;
        if (cmd === 'plugin:event|unlisten') return;
        qa.calls.push({ cmd, args });
        if (qa.hold === cmd) await new Promise((resolve) => (qa.resume = resolve));
        if (qa.fail[cmd]) throw Error(qa.fail[cmd]);
        if (cmd in replies) return structuredClone(replies[cmd]);
        switch (cmd) {
          case 'get_capture_status':
            return qa.active;
          case 'start_packet_capture':
            qa.active = true;
            return trace;
          case 'stop_packet_capture':
            qa.active = false;
            return {
              label: 'VPN',
              etl_path: trace,
              cab_path: null,
              duration_secs: 13,
              file_size_bytes: 4096,
              started_at: timestamp,
              completed_at: new Date().toISOString(),
              vpn_state_during: 'unknown',
            };
          case 'convert_capture_to_pcapng':
            return trace.replace('.etl', '.pcapng');
          case 'plugin:dialog|save':
            return qa.cancel ? null : 'C:\\QA\\' + args.options.defaultPath;
          case 'export_diagnostic_report':
            return args.outputPath;
          case 'run_latency_test': {
            const samples = qa.loss
              ? []
              : Array.from({ length: args.count }, (_, i) => 4 + 2 * (i % 2));
            return [
              {
                ...context,
                target: args.targets[0],
                samples,
                packets_sent: args.count,
                packets_received: samples.length,
                packet_loss_pct: qa.loss ? 100 : 0,
                min_ms: 4,
                max_ms: 6,
                median_ms: 5,
                p95_ms: 6,
                p99_ms: 6,
                avg_ms: qa.loss ? 0 : 5,
                jitter_ms: qa.loss ? 0 : 2,
                status: qa.loss ? 'fail' : 'pass',
              },
            ];
          }
          case 'run_dns_analysis': {
            const query = {
              ...context,
              query_name: args.domains[0],
              record_type: 'A',
              latency_ms: 7,
              status: 'pass',
              error: null,
              answers: [ip],
            };
            return {
              queries: [
                { ...query, resolver: 'system', resolver_label: 'Windows' },
                ...args.gpDnsServers.map((resolver) => ({
                  ...query,
                  resolver,
                  resolver_label: 'VPN',
                  answers: qa.mismatch ? ['192.0.2.9'] : [ip],
                })),
              ],
              dns_leak_detected: false,
              nrpt_rules: [],
              mismatches: qa.mismatch
                ? [
                    {
                      domain: query.query_name,
                      gp_result: ['192.0.2.9'],
                      system_result: [ip],
                      severity: 'warning',
                    },
                  ]
                : [],
            };
          }
          default:
            throw Error('Unexpected IPC call ' + cmd);
        }
      },
    };
  });
  await page.goto('/');
  await expect(page.getByText('QA-TOOLS', { exact: true })).toBeVisible();
  await button(page, 'Network tools').click();
}

test('all 15 probes show evidence, send approved parameters and export PDF and Excel snapshots', async ({
  page,
  baseURL,
}) => {
  test.setTimeout(90000);
  await desktop(page, baseURL);
  await button(page, 'Use gateway').click();
  await expect(destination(page)).toHaveValue('gateway.test');
  await button(page, 'Use portal').click();
  await expect(destination(page)).toHaveValue('portal.test');
  await page.getByLabel('Requests').selectOption({ label: '20' });
  const tests = [
    ['Latency & loss', '5.0 ms average', 'latency'],
    ['DNS resolution', 'Matching resolver answers', 'dns'],
    ['TLS certificate', '53 days until expiry', 'certificates'],
    ['Path MTU', '1392 B measured', 'mtu'],
    ['Routing table', '1 VPN route', 'routes'],
    ['PANGP adapter', 'Ethernet 7 · Up', 'pangp_adapter'],
    ['Local interfaces', '1 active interface'],
    ['Proxy settings', 'Proxy configuration retrieved', 'proxy'],
    ['Firewall rules', '0 potential blocks', 'firewall'],
    ['Filtering platform', '325 filters', 'wfp'],
    ['Adapter power', '1 adapter', 'nic_power'],
    ['Credential Guard', 'Credential Guard enabled', 'credential_guard'],
    ['Clock drift', 'Clock offset 0.005 s', 'clock_skew'],
    ['Other VPN clients', '0 clients detected', 'competing_vpns'],
    ['Configuration files', '1 file · pre logon'],
  ];
  for (const [name, summary] of tests) {
    await choose(page, name);
    await run(page);
    await expect(page.getByRole('alert')).toHaveCount(0);
    await expect(
      page.getByRole('heading', { level: 3 }).filter({ hasText: summary }),
    ).toBeVisible();
    const evidence = page.getByText('Technical evidence', { exact: true });
    const panel = page.locator('details pre');
    if (!(await panel.isVisible())) await evidence.click();
    await expect(panel).toBeVisible();
    expect(JSON.parse(await panel.textContent())).toBeTruthy();
    await evidence.click();
    if (name === 'Adapter power')
      await expect(page.getByText('Check adapter sleep behavior')).toBeVisible();
  }
  expect(await calls(page, 'run_latency_test')).toEqual([
    { targets: [{ host: 'portal.test', label: 'portal.test' }], count: 20, vpnContext: 'on_vpn' },
  ]);
  expect(await calls(page, 'run_dns_analysis')).toEqual([
    {
      domains: ['portal.test'],
      gpDnsServers: ['192.0.2.53'],
      systemDnsServers: [],
      vpnContext: 'on_vpn',
    },
  ]);
  expect(await calls(page, 'validate_cert')).toEqual([{ target: 'portal.test', port: 443 }]);
  expect(await calls(page, 'run_mtu_discovery')).toEqual([
    { target: 'portal.test', interfaceName: '' },
  ]);
  expect(await calls(page, 'capture_routes')).toEqual([{ vpnContext: 'on_vpn' }]);
  for (const format of ['pdf', 'xlsx']) {
    await page.getByLabel('Report type').selectOption(format);
    await button(page, 'Export 13 tests').click();
    await expect(page.getByText('Technical report saved.')).toBeVisible();
    const exported = (await calls(page, 'export_diagnostic_report')).at(-1);
    expect(exported).toMatchObject({
      format,
      outputPath: 'C:\\QA\\GP-Medic-tools.' + format,
      report: { hostname: 'QA-TOOLS', gp_medic_version: version },
    });
    for (const [, , key] of tests) if (key) expect(exported.report[key], key).toBeTruthy();
    for (const key of ['config', 'interfaces', 'capture'])
      expect(exported.report).not.toHaveProperty(key);
  }
});

test('destination validation, same-host comparisons and failed retries remove stale results', async ({
  page,
  baseURL,
}) => {
  await desktop(page, baseURL);
  await run(page);
  await expect(destination(page)).toBeFocused();
  await destination(page).fill('https://invalid.test/path');
  await run(page);
  await expect(page.getByRole('alert')).toContainText(/DNS name or IP/);
  expect(await calls(page, 'run_latency_test')).toEqual([]);
  await button(page, 'Use portal').click();
  await run(page);
  await page.evaluate(() => (window.qa.loss = true));
  await run(page);
  await expect(page.getByText('No ICMP replies')).toBeVisible();
  await expect(page.getByText(/Previous · .*5.0 ms average/)).toBeVisible();
  await button(page, 'Use gateway').click();
  await run(page);
  await expect(page.getByText(/Previous ·/)).toHaveCount(0);
  await fail(page, 'run_latency_test', 'Probe timed out');
  await run(page);
  await expect(page.getByRole('alert')).toContainText('Probe timed out');
  await expect(page.getByText(/previous reading/)).toBeVisible();
  await expect(page.getByText('Technical report')).toHaveCount(0);
  await button(page, 'Overview').click();
  await expect(page.getByText('No latency samples')).toBeVisible();
});

test('DNS requires a name and a current tunnel before using VPN resolvers', async ({
  page,
  baseURL,
}) => {
  await desktop(page, baseURL);
  await choose(page, 'DNS resolution');
  await destination(page).fill('192.0.2.1');
  await run(page);
  await expect(page.getByRole('alert')).toContainText('DNS name');
  await button(page, 'Use portal').click();
  await page.evaluate(() => (window.qa.replies.get_network_adapters[0].is_up = false));
  await run(page);
  await expect(page.getByRole('alert')).toContainText('VPN adapter changed');
  expect(await calls(page, 'run_dns_analysis')).toEqual([]);
  await page.evaluate(() => {
    window.qa.replies.get_network_adapters[0].is_up = true;
    window.qa.mismatch = true;
  });
  await run(page);
  await expect(page.getByText(/Answers differ/)).toBeVisible();
  await page.evaluate(() => (window.qa.replies.get_gp_info.state = 'disconnected'));
  await run(page);
  await expect(page.getByText(/Windows only/)).toBeVisible();
  expect((await calls(page, 'run_dns_analysis')).at(-1)).toMatchObject({
    gpDnsServers: [],
    vpnContext: 'off_vpn',
  });
});

test('report cancellation, export failure and retry preserve results and reset errors', async ({
  page,
  baseURL,
}) => {
  await desktop(page, baseURL);
  await choose(page, 'Proxy settings');
  await run(page);
  await page.evaluate(() => (window.qa.cancel = true));
  const exportTest = button(page, 'Export 1 test');
  await exportTest.click();
  expect(await calls(page, 'export_diagnostic_report')).toEqual([]);
  await page.evaluate(() => (window.qa.cancel = false));
  await fail(page, 'export_diagnostic_report', 'Destination is read-only');
  await exportTest.click();
  await expect(page.getByRole('alert')).toContainText('Destination is read-only');
  await fail(page, 'export_diagnostic_report');
  await exportTest.click();
  await expect(page.getByText('Technical report saved.')).toBeVisible();
  await expect(page.getByRole('alert')).toHaveCount(0);
});

test('capture needs consent, locks sources, handles stop and convert failures and permits one conversion', async ({
  page,
  baseURL,
}) => {
  await desktop(page, baseURL);
  await choose(page, 'Packet capture');
  const start = button(page, 'Start capture');
  await expect(start).toBeDisabled();
  await consent(page).check();
  await fail(page, 'start_packet_capture', 'Administrator rights required');
  await start.click();
  await expect(page.getByRole('alert')).toContainText('Administrator rights required');
  await expect(start).toBeDisabled();
  await fail(page, 'start_packet_capture');
  await consent(page).check();
  await start.click();
  await expect(page.getByText('Trace started · 60 second limit')).toBeVisible();
  expect((await calls(page, 'start_packet_capture')).at(-1)).toEqual({
    config: {
      max_size_mb: 64,
      max_duration_secs: 60,
      scenario: 'VpnDiagnostic',
      extra_providers: [],
      interface_filter: null,
      label: 'VPN',
    },
  });
  await button(page, 'Live device').click();
  await expect(button(page.getByRole('dialog'), 'Sample data')).toBeDisabled();
  await button(page, 'Close').click();
  await fail(page, 'stop_packet_capture', 'Still finalizing');
  await button(page, 'Stop capture').click();
  await expect(page.getByRole('alert')).toContainText('Still finalizing');
  await fail(page, 'stop_packet_capture');
  await button(page, 'Stop capture').click();
  await expect(page.getByText(/Trace saved · 13 s/)).toBeVisible();
  const convert = button(page, 'Convert to PCAPNG');
  await fail(page, 'convert_capture_to_pcapng', 'Cannot convert');
  await convert.click();
  await expect(page.getByRole('alert')).toContainText('Cannot convert');
  await fail(page, 'convert_capture_to_pcapng');
  await convert.click();
  await expect(page.getByText(/Converted to .*\.pcapng/)).toBeVisible();
  await expect(page.getByRole('alert')).toHaveCount(0);
  await expect(convert).toHaveCount(0);
  expect((await calls(page, 'convert_capture_to_pcapng')).at(-1).etlPath).toMatch(/\.etl$/);
  await expect(start).toBeDisabled();
});

test('operator can stop a trace while another check is still running', async ({
  page,
  baseURL,
}) => {
  await desktop(page, baseURL);
  await choose(page, 'Packet capture');
  await consent(page).check();
  await button(page, 'Start capture').click();
  await choose(page, 'Filtering platform');
  await page.evaluate(() => (window.qa.hold = 'analyze_wfp'));
  await run(page);
  await expect(button(page, 'Stop capture')).toBeEnabled();
  await button(page, 'Stop capture').click();
  await expect(button(page, 'Stop capture')).toHaveCount(0);
  await page.evaluate(() => window.qa.resume());
  await expect(page.getByText(/325 filters/)).toBeVisible();
  await choose(page, 'Packet capture');
  await expect(page.getByText(/Trace saved · 13 s/)).toBeVisible();
});

test('automatic trace completion is collected once even away from Network tools', async ({
  page,
  baseURL,
}) => {
  await desktop(page, baseURL);
  await choose(page, 'Packet capture');
  await consent(page).check();
  await button(page, 'Start capture').click();
  await button(page, 'Overview').click();
  await page.evaluate(() => (window.qa.active = false));
  await expect(page.getByText(/Packet capture finished/)).toBeVisible({ timeout: 10000 });
  await button(page, 'Network tools').click();
  await expect(page.getByText(/Trace saved · 13 s/)).toBeVisible();
  expect(await calls(page, 'stop_packet_capture')).toHaveLength(1);
  await button(page, 'Live device').click();
  await button(page.getByRole('dialog'), 'Sample data').click();
  await button(page, 'Network tools').click();
  await expect(page.getByText('Before testing')).toBeVisible();
  await expect(button(page, 'Run test')).toHaveCount(0);
  await button(page, 'Review known issues').click();
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Issue library');
  await button(page, 'Network tools').click();
  await button(page, 'Import logs').click();
  await expect(page.getByRole('dialog')).toBeVisible();
  await button(page, 'Close').click();
  await button(page, 'Use live device').click();
  await expect(page.getByText('QA-TOOLS', { exact: true })).toBeVisible();
});
