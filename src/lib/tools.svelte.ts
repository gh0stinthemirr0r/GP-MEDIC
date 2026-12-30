import * as api from './utils/tauri';
import type { Workspace } from './workspace.svelte';
import type { DiagnosticReport } from './types/diagnostics';
import { invoke } from '@tauri-apps/api/core';

export const toolInfo = {
  latency: [
    'Latency & loss',
    'Send ICMP echo requests to an approved host. Compare replies before and after connecting. Missing replies can also reflect ICMP policy.',
  ],
  dns: [
    'DNS resolution',
    'Compare IPv4 answers from the Windows resolver and VPN DNS servers for the same name. Review differences against your split DNS policy.',
  ],
  certificates: [
    'TLS certificate',
    'Check the server identity, certificate chain and expiry on TCP 443 with Windows trust settings. This check skips sign-in and revocation checks.',
  ],
  mtu: [
    'Path MTU',
    'Test IPv4 packet sizes with the DF flag set. Verify ICMP is permitted on this route before interpreting a failure.',
  ],
  routes: [
    'Routing table',
    'Inspect Windows routes and compare competing prefixes, interface metrics and the default gateway against the assigned network policy.',
  ],
  pangp_adapter: [
    'PANGP adapter',
    'Inspect the VPN driver, addresses, MTU and device status. Compare with the assigned tunnel IP.',
  ],
  interfaces: [
    'Local interfaces',
    'Review local and virtual adapters, configured gateways and DNS servers. Confirm active addresses belong to the intended interface.',
  ],
  proxy: [
    'Proxy settings',
    'Compare system, user and environment proxy settings. Verify the intended PAC or proxy configuration for the portal.',
  ],
  firewall: [
    'Firewall rules',
    'Inspect Windows Firewall policy for rules related to the VPN. Rule inventory alone cannot confirm traffic delivery.',
  ],
  wfp: [
    'Filtering platform',
    'Inspect Windows Filtering Platform metadata for local filter conflicts. Administrative privileges may be required.',
  ],
  nic_power: [
    'Adapter power',
    'Review power management settings on physical adapters and compare with the time of any sleep or resume failures.',
  ],
  credential_guard: [
    'Credential Guard',
    'Check Windows sign-in protections and policy compatibility. Keep security controls enabled while reviewing authentication options.',
  ],
  clock_skew: [
    'Clock drift',
    'Compare Windows time with the endpoint’s configured network time source. Verify the permitted skew with your identity team.',
  ],
  competing_vpns: [
    'Other VPN clients',
    'Review other running VPN clients. Correlate with active routes before attributing a failure to another client.',
  ],
  config: [
    'Configuration files',
    'List available GlobalProtect configuration files and the detected connection method without exposing raw configuration XML.',
  ],
  capture: [
    'Packet capture',
    'Collect a short Windows WFP/IPsec trace. Requires administrator rights. The local ETL may contain sensitive network data. Handle according to policy.',
  ],
} as const;
export type Tool = keyof typeof toolInfo;
export const tools = Object.keys(toolInfo) as Tool[];
export const needsHost = (key: Tool) => ['latency', 'dns', 'certificates', 'mtu'].includes(key);
export type Observation = {
  time: string;
  target: string;
  summary: string;
  data: unknown;
  warnings: string[];
};
type Findings = Partial<Record<Tool, Observation>>;
function observe(summary: string, data: unknown, warnings: string[] = []) {
  return { summary, data, warnings };
}
const count = (n: number, label: string) => n + ' ' + label + (n === 1 ? '' : 's');
type Adapter = { name: string; is_up: boolean; ip_addresses: string[]; dns_servers: string[] };
const readAdapters = () => invoke<Adapter[]>('get_network_adapters');

// Registry shortcuts can contain a URL, a host:port pair or a bare IPv6 address.
// Never send a path, user info or credentials into a probe.
export function shortcutHost(value: string | null | undefined, key: Tool) {
  const raw = value?.trim();
  if (!raw || /[\s\\@]/.test(raw) || (raw.includes('://') && !/^https?:\/\//i.test(raw))) return '';
  try {
    const source = /^[0-9a-f:.]+$/i.test(raw) && raw.split(':').length > 2 ? '[' + raw + ']' : raw;
    const url = new URL(/^https?:\/\//i.test(source) ? source : 'https://' + source);
    const host = url.hostname.replace(/^\[|\]$/g, '');
    if (!host || host.length > 253 || url.username || url.password) return '';
    if (
      !host.includes(':') &&
      host
        .replace(/\.$/, '')
        .split('.')
        .some(
          (part) =>
            !part ||
            part.length > 63 ||
            !/^[a-z\d-]+$/i.test(part) ||
            part.startsWith('-') ||
            part.endsWith('-'),
        )
    )
      return '';
    if (key === 'dns' && (host.includes(':') || /^[\d.]+$/.test(host))) return '';
    if (key === 'mtu' && host.includes(':')) return '';
    return host;
  } catch {
    return '';
  }
}

export class Toolbox {
  key = $state<Tool>('latency');
  host = $state('');
  count = $state(10);
  running = $state<Tool | null>(null);
  error = $state('');
  results = $state.raw<Findings>({});
  prior = $state.raw<Findings>({});
  trace = $state('');
  capturing = $state(false);
  stopping = $state(false);
  converted = $state('');
  converting = $state(false);
  approved = $state(false);
  data = $state.raw<Partial<DiagnosticReport>>({});
  private captureRevision = 0;
  private polling = false;
  private timer?: ReturnType<typeof setTimeout>;

  private watchTrace(w: Workspace) {
    clearTimeout(this.timer);
    if (this.capturing && w.tools === this) {
      this.timer = setTimeout(() => void this.syncTrace(w), 3000);
    }
  }

  // Keep watching while the operator visits other views. Discard polls that
  // started before a manual stop, a new trace, or an evidence-source change.
  async syncTrace(w: Workspace) {
    if (w.mode !== 'Live device' || w.tools !== this || this.polling) return;
    if (this.running === 'capture' || this.stopping) {
      this.watchTrace(w);
      return;
    }
    const revision = this.captureRevision;
    this.polling = true;
    try {
      const active = await api.getCaptureStatus();
      if (revision !== this.captureRevision || w.tools !== this || this.stopping) return;
      if (active) this.capturing = true;
      else if (this.capturing) await this.finishTrace(w, true);
    } catch (e) {
      if (revision === this.captureRevision && w.tools === this) this.error = String(e);
    } finally {
      this.polling = false;
      this.watchTrace(w);
    }
  }

  async finishTrace(w: Workspace, automatic = false) {
    if (!this.capturing || this.stopping || w.tools !== this || w.mode !== 'Live device') return;
    clearTimeout(this.timer);
    this.captureRevision++;
    // A slow probe must never postpone the operator's stop request. Keep
    // its busy state intact until that probe returns independently.
    this.stopping = true;
    try {
      const m = await api.stopPacketCapture();
      this.capturing = false;
      this.trace = m.etl_path;
      this.results = {
        ...this.results,
        capture: {
          ...observe('Trace saved · ' + m.duration_secs + ' s · ' + m.etl_path, m),
          target: '',
          time: m.completed_at,
        },
      };
      if (this.key === 'capture') this.error = '';
      if (automatic) w.notify('Packet capture finished. Open Packet capture to review the trace.');
    } catch (e) {
      // A failed stop may still be finalizing. Only a confirmed inactive
      // worker releases the lock on changing evidence sources.
      if (automatic) {
        this.capturing = false;
        this.trace = '';
        this.results = { ...this.results, capture: undefined };
      }
      this.error = String(e);
      if (this.key !== 'capture') w.notify('Capture finalization failed. ' + String(e));
    } finally {
      this.stopping = false;
      this.watchTrace(w);
    }
  }

  async run(w: Workspace) {
    if (this.running || w.mode !== 'Live device') return;
    const key = this.key,
      target = needsHost(key) ? this.host.trim() : '';
    if (key === 'capture' && this.capturing) return this.finishTrace(w);
    if (key === 'capture' && this.converting) return;
    this.running = key;
    this.error = '';
    // A failed retry must never promote the previous observation into a report.
    this.prior = { ...this.prior, [key]: this.results[key] ?? this.prior[key] };
    this.results = { ...this.results, [key]: undefined };
    if (key === 'latency') w.latency = null;
    if (key !== 'capture' && key !== 'interfaces' && key !== 'config') {
      const data = { ...this.data };
      delete data[key];
      this.data = data;
    }
    try {
      if (needsHost(key) && !target) throw Error('Enter a DNS name or IP address.');
      if (key === 'dns' && (target.includes(':') || /^[\d.]+$/.test(target)))
        throw Error('Enter a DNS name for the IPv4 lookup.');
      if (
        needsHost(key) &&
        (!/^[a-z\d.:-]+$/i.test(target) ||
          (target.includes(':') && target.split(':').length < 3) ||
          !shortcutHost(target, key))
      )
        throw Error('Enter one DNS name or IP address without a scheme, path or port.');
      const info = ['dns', 'latency', 'routes'].includes(key) ? await api.getGpInfo() : null;
      const ctx =
        info?.state === 'connected'
          ? 'on_vpn'
          : info?.state === 'disconnected'
            ? 'off_vpn'
            : 'unknown';
      const perform = async () => {
        switch (key) {
          case 'latency': {
            const data = await api.runLatencyTest(
              [{ label: target, host: target }],
              this.count,
              ctx,
            );
            const m = data[0];
            if (!m) throw Error('No result returned.');
            if (w.tools === this) w.latency = m;
            const notes = [];
            if (m.packets_sent < this.count)
              notes.push(
                'Time limit reached after ' + m.packets_sent + ' of ' + this.count + ' requests.',
              );
            if (!m.packets_received)
              notes.push('Check ICMP policy and use the TLS test to verify TCP 443 separately.');
            return observe(
              m.packets_received
                ? m.avg_ms.toFixed(1) +
                    ' ms average · ' +
                    m.packet_loss_pct.toFixed(1) +
                    '% loss · ' +
                    (m.packets_received > 1 ? m.jitter_ms.toFixed(1) + ' ms jitter' : 'One reply')
                : 'No ICMP replies',
              data,
              notes,
            );
          }
          case 'dns': {
            // Confirm the current adapter and tunnel address before querying any
            // resolver directly. The displayed snapshot can be paused or outdated.
            const ip = info?.vpn_ip;
            const adapter =
              info?.state === 'connected' && ip
                ? (await readAdapters()).find(
                    (a) =>
                      a.is_up && a.name === info.tunnel_interface && a.ip_addresses.includes(ip),
                  )
                : undefined;
            if (info?.state === 'connected' && !adapter)
              throw Error('The VPN adapter changed. Verify the tunnel and retry DNS.');
            const servers = [...new Set(adapter?.dns_servers ?? [])].slice(0, 5);
            const m = await api.runDnsAnalysis([target], servers, [], ctx);
            const success = m.queries.filter((q) => q.status === 'pass').length;
            const comparison = !servers.length
              ? 'Windows only · No VPN resolver comparison'
              : success < m.queries.length
                ? 'Incomplete resolver comparison'
                : m.mismatches.length
                  ? 'Answers differ · Review split DNS policy'
                  : 'Matching resolver answers';
            const notes = m.queries
              .filter((q) => q.status !== 'pass')
              .map((q) => q.resolver + ' · ' + (q.error || 'No IPv4 answer'));
            return observe(
              success + ' of ' + m.queries.length + ' successful · ' + comparison,
              m,
              notes,
            );
          }
          case 'certificates': {
            const m = await api.validateCert(target, 443);
            const expiry = m.chain[0]?.days_until_expiry;
            return observe(
              'Chain ' +
                (m.chain_valid ? 'trusted' : 'not validated') +
                ' · Name ' +
                (m.hostname_match ? 'matches' : 'mismatch') +
                ' · ' +
                (m.tls_version || 'TLS unavailable') +
                (expiry != null && expiry >= 0
                  ? ' · ' + count(expiry, 'day') + ' until expiry'
                  : ''),
              m,
              m.warnings,
            );
          }
          case 'routes': {
            const m = await api.captureRoutes(ctx);
            return observe(
              count(m.routes.length, 'route') +
                ' · ' +
                count(m.gp_route_count, 'VPN route') +
                ' · ' +
                count(m.conflicts.length, 'potential conflict'),
              m,
              m.conflicts.map((c) => c.description),
            );
          }
          case 'mtu': {
            const m = await api.runMtuDiscovery(target, '');
            return observe(
              m.discovered_mtu +
                ' B measured · ' +
                m.system_mtu +
                ' B interface MTU · ' +
                m.interface_name,
              m,
              m.fragmentation_detected
                ? [
                    'Windows reported a lower packet limit on this path. Confirm the tunnel MTU policy before changing settings.',
                  ]
                : [],
            );
          }
          case 'interfaces': {
            const data = await readAdapters();
            return observe(count(data.filter((i) => i.is_up).length, 'active interface'), data);
          }
          case 'nic_power': {
            const data = await api.checkNicPower();
            return observe(
              count(data.length, 'adapter'),
              data,
              data.flatMap((d) => (d.warning ? [d.warning] : [])),
            );
          }
          case 'config': {
            const files = await api.getGpConfigFiles(),
              method = await api.getConnectMethod();
            return observe(
              count(files.filter((f) => f.exists).length, 'file') +
                ' · ' +
                method.replaceAll('_', ' '),
              { files, method },
            );
          }
          case 'capture': {
            if (!this.approved) throw Error('Acknowledge the capture notice first.');
            this.captureRevision++;
            this.approved = false;
            this.trace = '';
            this.converted = '';
            const path = await api.startPacketCapture({
              max_size_mb: 64,
              max_duration_secs: 60,
              scenario: 'VpnDiagnostic',
              extra_providers: [],
              interface_filter: null,
              label: 'VPN',
            });
            this.capturing = true;
            this.watchTrace(w);
            return observe('Trace started · 60 second limit', { path });
          }
          default: {
            const calls = {
              proxy: api.detectProxy,
              pangp_adapter: api.inspectPangpAdapter,
              wfp: api.analyzeWfp,
              firewall: api.scanFirewall,
              credential_guard: api.detectCredentialGuard,
              clock_skew: api.checkClockSkew,
              competing_vpns: api.detectCompetingVpns,
            };
            const m = await calls[key]();
            const text =
              'found' in m
                ? m.found
                  ? m.name + ' · ' + m.status
                  : 'VPN adapter not found'
                : 'detected' in m
                  ? count(m.detected.length, 'client') + ' detected'
                  : 'total_filters' in m
                    ? count(m.total_filters, 'filter') +
                      ' · ' +
                      m.gp_filters.length +
                      ' associated with GlobalProtect'
                    : 'gp_rules' in m
                      ? count(m.gp_rules.length, 'GlobalProtect rule') +
                        ' · ' +
                        count(m.blocking_rules.length, 'potential block')
                      : 'skew_seconds' in m
                        ? m.skew_seconds === null
                          ? 'Clock offset unavailable'
                          : 'Clock offset ' + m.skew_seconds.toFixed(3) + ' s · ' + m.ntp_server
                        : 'credential_guard_enabled' in m
                          ? 'Credential Guard ' +
                            (m.credential_guard_enabled ? 'enabled' : 'not detected')
                          : 'Proxy configuration retrieved';
            return observe(text, m, m.warnings);
          }
        }
      };
      const result = await perform();
      this.results = {
        ...this.results,
        [key]: { ...result, time: new Date().toISOString(), target },
      };
      if (!['interfaces', 'config', 'capture'].includes(key))
        this.data = { ...this.data, [key]: result.data };
    } catch (e) {
      this.error = String(e);
    } finally {
      this.running = null;
    }
  }
}
