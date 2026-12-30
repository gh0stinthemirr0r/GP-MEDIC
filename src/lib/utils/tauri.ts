import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type { GpConnectionInfo, ConnectionStateChange, LogEntry, SystemInfo } from '$lib/types';
import type {
  PingTarget,
  LatencyResult,
  DnsAnalysisResult,
  RouteAnalysisResult,
  MtuResult,
  CertValidationResult,
} from '$lib/types/diagnostics';

export async function getConnectionState(): Promise<string> {
  return invoke<string>('get_connection_state');
}

export async function getGpInfo(): Promise<GpConnectionInfo> {
  return invoke<GpConnectionInfo>('get_gp_info');
}

export interface LogFileStatus {
  error?: string | null;
  path: string;
  exists: boolean;
  size_bytes: number | null;
  source: string;
}

export async function getLogFileStatus(): Promise<LogFileStatus[]> {
  return invoke<LogFileStatus[]>('get_log_file_status');
}

export async function getRecentLogs(count?: number): Promise<LogEntry[]> {
  return invoke<LogEntry[]>('get_recent_logs', { count: count ?? 100 });
}

export async function searchLogs(query: string, maxResults?: number): Promise<LogEntry[]> {
  return invoke<LogEntry[]>('search_logs', { query, maxResults: maxResults ?? 50 });
}

export async function getSystemInfo(): Promise<SystemInfo> {
  return invoke<SystemInfo>('get_system_info');
}

export function onConnectionStateChange(
  callback: (change: ConnectionStateChange) => void,
): Promise<UnlistenFn> {
  return listen<ConnectionStateChange>('gp://connection-state', (event) => {
    callback(event.payload);
  });
}

export function onLogEntry(callback: (entry: LogEntry) => void): Promise<UnlistenFn> {
  return listen<LogEntry>('gp://log-entry', (event) => {
    callback(event.payload);
  });
}

export function onLogBatch(callback: (entries: LogEntry[]) => void): Promise<UnlistenFn> {
  return listen<LogEntry[]>('gp://log-batch', (event) => {
    callback(event.payload);
  });
}

// --- Diagnostic Commands (Phase 2) ---

export async function runLatencyTest(
  targets: PingTarget[],
  count?: number,
  vpnContext?: string,
): Promise<LatencyResult[]> {
  return invoke<LatencyResult[]>('run_latency_test', {
    targets,
    count,
    vpnContext: vpnContext ?? 'unknown',
  });
}

export async function runDnsAnalysis(
  domains: string[],
  gpDnsServers: string[],
  systemDnsServers: string[],
  vpnContext?: string,
): Promise<DnsAnalysisResult> {
  return invoke<DnsAnalysisResult>('run_dns_analysis', {
    domains,
    gpDnsServers,
    systemDnsServers,
    vpnContext: vpnContext ?? 'unknown',
  });
}

export async function captureRoutes(vpnContext?: string): Promise<RouteAnalysisResult> {
  return invoke<RouteAnalysisResult>('capture_routes', {
    vpnContext: vpnContext ?? 'unknown',
  });
}

export async function runMtuDiscovery(target: string, interfaceName: string): Promise<MtuResult> {
  return invoke<MtuResult>('run_mtu_discovery', { target, interfaceName });
}

export async function validateCert(target: string, port?: number): Promise<CertValidationResult> {
  return invoke<CertValidationResult>('validate_cert', { target, port });
}

// --- Log Intelligence Commands (Phase 3) ---

import type { DisconnectEvent, DisconnectStats } from '$lib/types/analysis';

export async function classifyDisconnects(): Promise<DisconnectEvent[]> {
  return invoke<DisconnectEvent[]>('classify_disconnects_cmd');
}

export async function getDisconnectStats(): Promise<DisconnectStats> {
  return invoke<DisconnectStats>('get_disconnect_stats');
}

// --- Session Commands (Phase 4) ---

import type { Session, SessionAttachment } from '$lib/types/session';

export async function createSession(
  name: string,
  ticketId?: string | null,
  affectedUser?: string | null,
  description?: string | null,
  priority?: string,
): Promise<Session> {
  return invoke<Session>('create_session', {
    name,
    ticketId: ticketId ?? null,
    affectedUser: affectedUser ?? null,
    description: description ?? null,
    priority: priority ?? 'medium',
  });
}

export async function listSessions(): Promise<Session[]> {
  return invoke<Session[]>('list_sessions');
}

export async function updateSessionStatus(sessionId: string, status: string): Promise<void> {
  return invoke<void>('update_session_status', { sessionId, status });
}

export async function attachToSession(
  sessionId: string,
  eventType: string,
  data: unknown,
): Promise<void> {
  return invoke<void>('attach_to_session', { sessionId, eventType, data });
}

export async function getSessionEvents(sessionId: string): Promise<SessionAttachment[]> {
  return invoke<SessionAttachment[]>('get_session_events', { sessionId });
}

export async function deleteSession(sessionId: string): Promise<void> {
  return invoke<void>('delete_session', { sessionId });
}

export async function exportSession(
  sessionId: string,
  format: string,
  outputPath?: string | null,
): Promise<string> {
  return invoke<string>('export_session', { sessionId, format, outputPath: outputPath ?? null });
}

// --- Health & Monitoring Commands (Phase 5) ---

import type { HealthScore, MetricPoint } from '$lib/types/health';

export async function getHealthScore(): Promise<HealthScore | null> {
  return invoke<HealthScore | null>('get_health_score');
}

export async function getMetricHistory(metricName: string, hours?: number): Promise<MetricPoint[]> {
  return invoke<MetricPoint[]>('get_metric_history', { metricName, hours });
}

// --- GP Config & Connection Mode ---

import type {
  ConfigFileInfo,
  GpConnectMethod,
  WfpAnalysisResult,
  CaptureConfig,
  CaptureResult,
  ProxyConfig,
  NicPowerSettings,
  PangpAdapterInfo,
  CredentialGuardInfo,
  FirewallAnalysis,
  ClockSkewResult,
  CompetingVpnResult,
} from '$lib/types/phase7';

export async function getGpConfigFiles(): Promise<ConfigFileInfo[]> {
  return invoke<ConfigFileInfo[]>('get_gp_config_files');
}

export async function getConnectMethod(): Promise<GpConnectMethod> {
  return invoke<GpConnectMethod>('get_connect_method');
}

export async function analyzeWfp(): Promise<WfpAnalysisResult> {
  return invoke<WfpAnalysisResult>('analyze_wfp');
}

export async function startPacketCapture(config: CaptureConfig): Promise<string> {
  return invoke<string>('start_packet_capture', { config });
}

export async function stopPacketCapture(): Promise<CaptureResult> {
  return invoke<CaptureResult>('stop_packet_capture');
}

export async function getCaptureStatus(): Promise<boolean> {
  return invoke<boolean>('get_capture_status');
}

export async function convertCaptureTopcapng(etlPath: string): Promise<string> {
  return invoke<string>('convert_capture_to_pcapng', { etlPath });
}

export async function detectProxy(): Promise<ProxyConfig> {
  return invoke<ProxyConfig>('detect_proxy');
}

export async function checkNicPower(): Promise<NicPowerSettings[]> {
  return invoke<NicPowerSettings[]>('check_nic_power');
}

export async function inspectPangpAdapter(): Promise<PangpAdapterInfo> {
  return invoke<PangpAdapterInfo>('inspect_pangp_adapter');
}

export async function detectCredentialGuard(): Promise<CredentialGuardInfo> {
  return invoke<CredentialGuardInfo>('detect_credential_guard');
}

export async function scanFirewall(): Promise<FirewallAnalysis> {
  return invoke<FirewallAnalysis>('scan_firewall');
}

export async function checkClockSkew(): Promise<ClockSkewResult> {
  return invoke<ClockSkewResult>('check_clock_skew');
}

export async function detectCompetingVpns(): Promise<CompetingVpnResult> {
  return invoke<CompetingVpnResult>('detect_competing_vpns');
}

// --- Report Export ---

import type { DiagnosticReport } from '$lib/types/diagnostics';

export async function exportDiagnosticReport(
  report: DiagnosticReport,
  format: 'pdf' | 'xlsx',
  outputPath: string,
): Promise<string> {
  return invoke<string>('export_diagnostic_report', { report, format, outputPath });
}

// --- Windows Events ---

export async function queryWindowsEvents(hoursBack?: number): Promise<LogEntry[]> {
  return invoke<LogEntry[]>('query_windows_events', { hoursBack });
}

// --- Session Monitoring ---

import type {
  MonitoringSessionInfo,
  StateTransitionRecord,
  SessionDisconnectAnalysis,
} from '$lib/types/session';

export async function startMonitoring(sessionId: string): Promise<void> {
  return invoke<void>('start_monitoring', { sessionId });
}

export async function stopMonitoring(): Promise<MonitoringSessionInfo | null> {
  return invoke<MonitoringSessionInfo | null>('stop_monitoring');
}

export async function getMonitoringStatus(): Promise<MonitoringSessionInfo | null> {
  return invoke<MonitoringSessionInfo | null>('get_monitoring_status');
}

export async function getSessionDisconnectAnalysis(
  sessionId: string,
): Promise<SessionDisconnectAnalysis> {
  return invoke<SessionDisconnectAnalysis>('get_session_disconnect_analysis', { sessionId });
}

export async function getSessionStateTransitions(
  sessionId: string,
): Promise<StateTransitionRecord[]> {
  return invoke<StateTransitionRecord[]>('get_session_state_transitions', { sessionId });
}

interface MonitoringEvent {
  session_id: string;
  session_name: string;
}

export function onMonitoringStarted(
  callback: (event: MonitoringEvent) => void,
): Promise<UnlistenFn> {
  return listen<MonitoringEvent>('gp://monitoring-started', (event) => {
    callback(event.payload);
  });
}

export function onMonitoringStopped(
  callback: (event: MonitoringEvent) => void,
): Promise<UnlistenFn> {
  return listen<MonitoringEvent>('gp://monitoring-stopped', (event) => {
    callback(event.payload);
  });
}
