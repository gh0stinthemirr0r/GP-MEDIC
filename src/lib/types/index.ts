// Connection Types
export type ConnectionState =
  | 'disconnected'
  | 'connecting'
  | 'connected'
  | 'disconnecting'
  | 'reconnecting'
  | 'not_installed'
  | 'service_only'
  | 'unknown';

export type DetectionMethod = 'process_scan' | 'corroborated' | 'network_adapter' | 'registry';

export interface GatewayInfo {
  hash: string;
  ipv4: string | null;
  ipv6: string | null;
}

export interface ConnectionDetectionDetails {
  // Process layer
  agent_pid: number | null;
  service_pid: number | null;
  agent_running: boolean;
  service_running: boolean;

  // Adapter layer
  pangp_adapter_active: boolean;
  pangp_adapter_ip: string | null;
  pangp_adapter_name: string | null;

  // Registry layer
  registry_is_connected: boolean | null;
  registry_portal: string | null;
  registry_gateway: string | null;
  registry_username: string | null;
  registry_domain: string | null;
  registry_vpn_ip: string | null;
  registry_dns_servers: string[];
  registry_dns_suffixes: string[];
  registry_gateways: GatewayInfo[];
  registry_disabled: boolean;
  registry_last_hip_time: number | null;
  registry_last_logout_time: number | null;

  // Installation info
  gp_version: string | null;
  gp_previous_version: string | null;
  install_path: string | null;
  install_history: string | null;

  // Correlation results
  detection_method: DetectionMethod;
  detection_confidence: number;
  detection_duration_ms: number;
}

export interface GpConnectionInfo {
  state: ConnectionState;

  portal: string | null;
  gateway: string | null;
  username: string | null;
  domain: string | null;
  vpn_ip: string | null;

  dns_servers: string[];
  dns_suffixes: string[];
  tunnel_interface: string | null;

  known_gateways: GatewayInfo[];

  gp_version: string | null;
  gp_previous_version: string | null;
  install_path: string | null;

  agent_running: boolean;
  service_running: boolean;

  last_hip_send: string | null;
  last_logout: string | null;
  captured_at: string;

  detection_details: ConnectionDetectionDetails | null;
}

export interface ConnectionStateChange {
  previous: ConnectionState;
  current: ConnectionState;
  timestamp: string;
  info: GpConnectionInfo;
}

// Log Types
export type LogSource = 'pan_gpa' | 'pan_gps' | 'pan_gp_hip' | 'windows_event' | 'system';
export type LogSeverity = 'debug' | 'info' | 'warning' | 'error' | 'critical';

export interface LogMetadata {
  ip_addresses: string[];
  error_codes: string[];
  component: string | null;
  pid: number | null;
  tid: number | null;
}

export interface LogEntry {
  id: string;
  timestamp: string;
  source: LogSource;
  severity: LogSeverity;
  message: string;
  raw_line: string;
  metadata: LogMetadata;
  line_number: number;
}

// System Types
export interface SystemInfo {
  hostname: string;
  os_version: string;
  cpu_count: number;
  total_memory_mb: number;
}
