export interface ConfigFileInfo {
  name: string;
  path: string;
  exists: boolean;
  size_bytes: number;
  last_modified: string | null;
}

// Connection Mode
export type GpConnectMethod = 'pre_logon' | 'user_logon' | 'on_demand' | 'always_on' | 'unknown';

// Phase 7: WFP Analysis
export interface WfpFilter {
  filter_id: string;
  filter_name: string;
  provider: string;
  layer: string;
  action: string;
  weight: string;
  conditions: string[];
  is_gp_filter: boolean;
}

export interface WfpAnalysisResult {
  total_filters: number;
  gp_filters: WfpFilter[];
  blocking_filters: WfpFilter[];
  warnings: string[];
  timestamp: string;
}

// Phase 7: Packet Capture
export type CaptureScenario =
  'InternetClient' | 'VpnDiagnostic' | 'NetConnection' | 'FullDiagnostic';

export interface CaptureConfig {
  max_size_mb: number;
  max_duration_secs: number;
  scenario: CaptureScenario;
  extra_providers: string[];
  interface_filter: string | null;
  label: string;
}

export interface CaptureResult {
  label: string;
  etl_path: string;
  cab_path: string | null;
  duration_secs: number;
  file_size_bytes: number;
  started_at: string;
  completed_at: string;
  vpn_state_during: string;
}

// Phase 7: Proxy Detection
export interface ProxyConfig {
  winhttp: WinHttpProxyInfo;
  wininet: WinInetProxyInfo;
  env_vars: EnvProxyInfo;
  warnings: string[];
}

export interface WinHttpProxyInfo {
  proxy_server: string | null;
  bypass_list: string | null;
  pac_url: string | null;
  auto_detect: boolean;
}

export interface WinInetProxyInfo {
  enabled: boolean;
  proxy_server: string | null;
  bypass_list: string | null;
  pac_url: string | null;
  auto_detect: boolean;
}

export interface EnvProxyInfo {
  http_proxy: string | null;
  https_proxy: string | null;
  no_proxy: string | null;
}

// Phase 7: NIC Power Management
export interface NicPowerSettings {
  adapter_name: string;
  allow_power_off: boolean;
  allow_wake: boolean;
  allow_magic_packet_wake: boolean;
  is_gp_adapter: boolean;
  warning: string | null;
}

// Phase 7: PANGP Adapter Inspection
export interface PangpAdapterInfo {
  found: boolean;
  name: string;
  description: string;
  status: string;
  driver_version: string | null;
  driver_date: string | null;
  mac_address: string | null;
  ip_addresses: string[];
  mtu: number | null;
  device_error_code: number | null;
  device_error_message: string | null;
  warnings: string[];
}

// Phase 7: Credential Guard Detection
export interface CredentialGuardInfo {
  credential_guard_enabled: boolean;
  device_guard_enabled: boolean;
  virtualization_based_security: boolean;
  windows_hello_configured: boolean;
  warnings: string[];
}

// Phase 7: Firewall Analysis
export interface FirewallAnalysis {
  gp_rules: FirewallRule[];
  blocking_rules: FirewallRule[];
  esp_allowed: boolean;
  udp_4501_allowed: boolean;
  tcp_443_allowed: boolean;
  warnings: string[];
}

export interface FirewallRule {
  name: string;
  direction: string;
  action: string;
  protocol: string;
  local_port: string;
  remote_port: string;
  program: string | null;
  enabled: boolean;
}

// Phase 7: Clock Skew
export interface ClockSkewResult {
  local_time: string;
  ntp_time: string | null;
  skew_seconds: number | null;
  skew_acceptable: boolean;
  ntp_server: string;
  domain_controller_time: string | null;
  dc_skew_seconds: number | null;
  warnings: string[];
}

// Phase 7: Competing VPN Detection
export interface CompetingVpnResult {
  detected: CompetingVpn[];
  warnings: string[];
}

export interface CompetingVpn {
  name: string;
  process_name: string;
  pid: number | null;
  running: boolean;
  adapter_present: boolean;
  conflict_level: string;
  description: string;
}
