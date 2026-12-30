import type { GpConnectionInfo, LogEntry, LogSeverity, LogSource } from '../types/index';

export function sampleData(at: number) {
  const iso = (seconds: number) => new Date(at - seconds * 1000).toISOString();
  const info: GpConnectionInfo = {
    state: 'connected',
    portal: 'vpn.example.com',
    gateway: 'us-west-01',
    username: 'alex',
    domain: 'example.com',
    vpn_ip: '10.42.8.156',
    dns_servers: ['10.42.0.2', '10.42.0.3'],
    dns_suffixes: ['corp.example.com'],
    tunnel_interface: 'PANGP Virtual Ethernet Adapter',
    known_gateways: [],
    gp_version: '6.3.3-711',
    gp_previous_version: '6.2.8',
    install_path: null,
    agent_running: true,
    service_running: true,
    last_hip_send: iso(45),
    last_logout: null,
    captured_at: iso(0),
    detection_details: null,
  };
  const rows: [number, LogSource, LogSeverity, string][] = [
    [8463, 'pan_gpa', 'info', 'Portal authentication completed'],
    [8460, 'pan_gps', 'info', 'IPsec tunnel established'],
    [8450, 'pan_gps', 'info', 'VPN address assigned to PANGP adapter'],
    [5487, 'pan_gps', 'info', 'Gateway configuration received'],
    [2601, 'pan_gps', 'info', 'IPsec key renewal completed'],
    [1232, 'pan_gps', 'info', 'VPN route table updated'],
    [662, 'pan_gps', 'warning', 'Failed to apply domain exclusion after network change'],
    [478, 'pan_gpa', 'info', 'Portal configuration refreshed'],
    [321, 'pan_gps', 'info', 'Gateway keepalive received'],
    [142, 'pan_gps', 'warning', 'DNS query took 284 ms on the primary resolver'],
    [45, 'pan_gp_hip', 'info', 'HIP report submitted successfully'],
    [8, 'pan_gps', 'info', 'Gateway connection verified'],
  ];
  const logs: LogEntry[] = rows.map(([sec, source, severity, message], index) => ({
    id: String(index),
    source,
    severity,
    message,
    timestamp: iso(sec),
    raw_line: iso(sec) + ' ' + severity + ' ' + message,
    metadata: { component: null, error_codes: [], pid: null, tid: null, ip_addresses: [] },
    line_number: index + 1,
  }));
  return {
    info,
    logs,
    system: {
      hostname: 'DESKTOP-7K2M9F',
      os_version: 'Windows 11 Pro 24H2',
      cpu_count: 8,
      total_memory_mb: 16384,
    },
  };
}

export const sampleLatency = [
  19, 21, 20, 22, 26, 20, 19, 21, 23, 24, 22, 25, 28, 24, 23, 26, 29, 23, 22, 24, 20, 19, 18, 20,
  22, 19, 22, 26, 23, 24, 26, 21, 19, 23, 24, 28, 24, 22, 25, 24, 21, 19, 22, 25, 22, 20, 25, 26,
  31, 28, 25, 23, 21, 24, 20, 19, 21, 28, 23, 22, 21, 25, 29, 26, 24, 25, 19, 21, 25, 22, 25, 24,
  29, 33, 28, 25, 26, 23, 24, 21, 23, 29, 27, 24, 26, 23, 20, 21, 19, 20, 24, 25, 22, 24, 29, 38,
  32, 26, 23, 24, 22, 19, 21, 26, 28, 26, 23, 21, 18, 20, 25, 24, 22, 21, 26, 29, 27, 23, 21, 24,
  24,
];
