import { test, expect } from '@playwright/test';

// Only the local app is served over HTTP. The Windows bridge and log stream
// live in the browser context and do not invoke any real probes.
async function openDevice(page, baseURL, connected) {
  const origin = new URL(baseURL).origin;
  await page.route('**/*', (route) =>
    new URL(route.request().url()).origin === origin ? route.continue() : route.abort(),
  );
  await page.addInitScript((up) => {
    const captured_at = new Date().toISOString();
    const info = {
      state: up ? 'connected' : 'not_installed',
      portal: up ? 'portal.test' : null,
      gateway: up ? 'gateway.test' : null,
      vpn_ip: up ? '192.0.2.18' : null,
      gp_version: up ? '6.3.4' : null,
      service_running: up,
      agent_running: up,
      tunnel_interface: up ? 'Ethernet 8' : null,
      dns_servers: up ? ['192.0.2.53'] : [],
      dns_suffixes: [],
      known_gateways: [],
      captured_at,
      detection_details: {
        detection_method: 'corroborated',
        registry_is_connected: up ? true : null,
        pangp_adapter_active: up,
        pangp_adapter_ip: up ? '192.0.2.18' : null,
      },
    };
    function row(id, source, message, severity = 'info') {
      return {
        id,
        source,
        message,
        severity,
        timestamp: captured_at,
        raw_line: message,
        line_number: 1,
        metadata: { component: null, error_codes: [], ip_addresses: [], pid: null, tid: null },
      };
    }
    const logs = up ? [row('first', 'pan_gps', 'Native service ready')] : [];
    const callbacks = new Map();
    const listeners = new Map();
    let nextId = 1;
    window.isTauri = true;
    window.__TAURI_EVENT_PLUGIN_INTERNALS__ = {
      unregisterListener(event, id) {
        listeners.delete(event);
        callbacks.delete(id);
      },
    };
    window.__TAURI_INTERNALS__ = {
      transformCallback(fn) {
        const id = nextId++;
        callbacks.set(id, fn);
        return id;
      },
      async invoke(command, args) {
        switch (command) {
          case 'plugin:event|listen':
            listeners.set(args.event, args.handler);
            return args.handler;
          case 'plugin:event|unlisten':
            return;
          case 'get_gp_info':
            return structuredClone(info);
          case 'get_system_info':
            return {
              hostname: 'LIVE-QA-01',
              os_version: 'Windows 11',
              cpu_count: 4,
              total_memory_mb: 8192,
            };
          case 'get_monitoring_status':
            return null;
          case 'get_recent_logs':
            return structuredClone(logs.slice(0, args.count));
          case 'query_windows_events':
            return [row('windows', 'windows_event', 'Windows adapter resumed')];
          default:
            throw new Error('Unexpected native command ' + command);
        }
      },
    };
    window.emitTestLog = () => {
      const event = 'gp://log-batch';
      const id = listeners.get(event);
      const entry = row('second', 'pan_gpa', 'DNS lookup failed on QA endpoint', 'error');
      logs.unshift(entry);
      callbacks.get(id)({ id, event, payload: [entry] });
    };
  }, connected);
  await page.goto('/');
  await expect(page.getByRole('button', { name: 'Live device', exact: true })).toBeVisible();
  await expect(page.getByRole('main').getByText('LIVE-QA-01', { exact: true })).toBeVisible();
  await expectLiveOnly(page);
}

async function expectLiveOnly(page) {
  await expect(page.locator('body')).not.toContainText(
    /DESKTOP-7K2M9F|us-west-01|10\.42\.8\.156|DNS query took 284 ms/,
  );
  await expect(page.getByText('No latency samples', { exact: true })).toBeVisible();
  await expect(page.getByLabel('Chart range')).toHaveCount(0);
  await expect(page.getByRole('alert')).toHaveCount(0);
}

test('connected device uses live IPC evidence and retains Windows events when rescanned', async ({
  page,
  baseURL,
}) => {
  await openDevice(page, baseURL, true);
  await expect(page.getByText('Connected', { exact: true })).toBeVisible();
  await expect(page.getByText('gateway.test', { exact: true })).toBeVisible();
  await expect(page.getByText('192.0.2.18', { exact: true })).toBeVisible();
  await expect(page.getByText('Native service ready')).toBeVisible();
  await page.evaluate(() => window.emitTestLog());
  await expect(page.getByText('DNS lookup failed on QA endpoint')).toBeVisible();

  await page.getByRole('button', { name: 'View logs' }).click();
  await page.getByRole('button', { name: 'Include Windows events' }).click();
  await expect(page.getByText('Windows adapter resumed')).toBeVisible();
  await page.getByRole('button', { name: 'Overview', exact: true }).click();
  await page.getByRole('button', { name: 'Run diagnostics' }).click();
  await expect(page.getByText(/Live device · 3 events/)).toBeVisible();
  await expect(
    page.getByRole('button', { name: /Tunnel address.*192\.0\.2\.18.*Passed/ }),
  ).toBeVisible();
  const dns = page.getByRole('button', { name: /DNS resolution.*1 matching event.*Warning/ });
  await dns.click();
  await expect(
    page.getByRole('button', { name: /DNS lookup failed on QA endpoint/ }),
  ).toBeVisible();
});

test('missing client stays unmeasured after a round trip through sample data', async ({
  page,
  baseURL,
}) => {
  await openDevice(page, baseURL, false);
  await expect(page.getByText('Client not found', { exact: true })).toBeVisible();
  await expect(page.getByText('No recent events')).toBeVisible();
  await page.getByRole('button', { name: 'Live device' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Sample data' }).click();
  await expect(page.getByText('us-west-01', { exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Sample data' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Live device' }).click();
  await expect(page.getByText('Client not found', { exact: true })).toBeVisible();
  await expectLiveOnly(page);
  await page.getByRole('button', { name: 'Run diagnostics' }).click();
  await expect(page.getByRole('button', { name: /GlobalProtect client.*Failed/ })).toBeVisible();
  await expect(page.getByRole('button', { name: /PanGPS service.*Failed/ })).toBeVisible();
  await expect(
    page.getByRole('button', { name: /DNS resolution.*No events loaded.*Unmeasured/ }),
  ).toBeVisible();
});
