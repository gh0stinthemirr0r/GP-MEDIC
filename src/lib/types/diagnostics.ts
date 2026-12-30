export type DiagnosticStatus = 'pass' | 'warning' | 'fail' | 'error' | 'skipped' | 'running';
export type VpnContext = 'on_vpn' | 'off_vpn' | 'unknown';

export interface PingTarget {
  host: string;
  label: string;
}

export interface LatencyResult {
  target: PingTarget;
  samples: number[];
  min_ms: number;
  max_ms: number;
  avg_ms: number;
  median_ms: number;
  p95_ms: number;
  p99_ms: number;
  jitter_ms: number;
  packet_loss_pct: number;
  packets_sent: number;
  packets_received: number;
  status: DiagnosticStatus;
  vpn_context: VpnContext;
  timestamp: string;
}

export interface LatencyComparison {
  on_vpn: LatencyResult | null;
  off_vpn: LatencyResult | null;
  overhead_ms: number | null;
  overhead_pct: number | null;
}

export interface DnsQueryResult {
  query_name: string;
  record_type: string;
  resolver: string;
  resolver_label: string;
  answers: string[];
  latency_ms: number;
  status: DiagnosticStatus;
  error: string | null;
  vpn_context: VpnContext;
  timestamp: string;
}

export interface DnsAnalysisResult {
  queries: DnsQueryResult[];
  dns_leak_detected: boolean;
  nrpt_rules: NrptRule[];
  mismatches: DnsMismatch[];
}

export interface NrptRule {
  namespace: string;
  dns_servers: string[];
  is_direct_access: boolean;
}

export interface DnsMismatch {
  domain: string;
  gp_result: string[];
  system_result: string[];
  severity: DiagnosticStatus;
}

export interface RouteEntry {
  destination: string;
  netmask: string;
  gateway: string;
  interface_addr: string;
  interface_name: string | null;
  metric: number;
  is_gp_route: boolean;
}

export interface RouteAnalysisResult {
  routes: RouteEntry[];
  gp_route_count: number;
  system_route_count: number;
  default_gateway: string | null;
  vpn_gateway: string | null;
  conflicts: RouteConflict[];
  vpn_context: VpnContext;
  timestamp: string;
}

export interface RouteConflict {
  destination: string;
  gp_route: RouteEntry;
  system_route: RouteEntry;
  description: string;
}

export interface MtuResult {
  target: string;
  interface_name: string;
  discovered_mtu: number;
  system_mtu: number;
  fragmentation_detected: boolean;
  recommended_mtu: number;
  status: DiagnosticStatus;
  test_log: MtuProbe[];
  timestamp: string;
}

export interface MtuProbe {
  size: number;
  success: boolean;
  latency_ms: number | null;
}

export interface CertificateInfo {
  subject: string;
  issuer: string;
  serial: string;
  not_before: string;
  not_after: string;
  days_until_expiry: number;
  san_entries: string[];
  is_expired: boolean;
  is_self_signed: boolean;
  signature_algorithm: string;
  key_usage: string[];
}

export interface CertValidationResult {
  target: string;
  port: number;
  chain: CertificateInfo[];
  chain_valid: boolean;
  hostname_match: boolean;
  revocation_checked: boolean;
  revocation_status: string | null;
  tls_version: string;
  cipher_suite: string;
  status: DiagnosticStatus;
  warnings: string[];
  timestamp: string;
}

// Phase 9: Diagnostic Report (aggregated for export)
export interface DiagnosticReport {
  hostname: string;
  generated_at: string;
  gp_medic_version: string;
  vpn_context: string | null;
  // Core diagnostics
  latency: LatencyResult[] | null;
  dns: DnsAnalysisResult | null;
  routes: RouteAnalysisResult | null;
  mtu: MtuResult | null;
  certificates: CertValidationResult | null;
  // Extended diagnostics
  wfp: import('$lib/types/phase7').WfpAnalysisResult | null;
  proxy: import('$lib/types/phase7').ProxyConfig | null;
  nic_power: import('$lib/types/phase7').NicPowerSettings[] | null;
  pangp_adapter: import('$lib/types/phase7').PangpAdapterInfo | null;
  credential_guard: import('$lib/types/phase7').CredentialGuardInfo | null;
  firewall: import('$lib/types/phase7').FirewallAnalysis | null;
  clock_skew: import('$lib/types/phase7').ClockSkewResult | null;
  competing_vpns: import('$lib/types/phase7').CompetingVpnResult | null;
}
