export type SessionStatus =
  'created' | 'active' | 'paused' | 'completed' | 'archived' | 'monitoring';
export type SessionPriority = 'low' | 'medium' | 'high' | 'critical';

export interface Session {
  id: string;
  name: string;
  ticket_id: string | null;
  affected_user: string | null;
  description: string | null;
  priority: SessionPriority;
  status: SessionStatus;
  tags: string[];
  created_at: string;
  updated_at: string;
}

export interface SessionAttachment {
  id: string;
  session_id: string;
  attachment_type: AttachmentType;
  data: unknown;
  timestamp: string;
  notes: string | null;
}

export type AttachmentType =
  | 'diagnostic_snapshot'
  | 'log_snapshot'
  | 'connection_state'
  | 'route_table'
  | 'dns_analysis'
  | 'pattern_matches'
  | 'disconnect_analysis'
  | 'monitoring_summary'
  | 'note';

// --- Monitoring Session Types ---

export interface MonitoringSessionInfo {
  session_id: string;
  session_name: string;
  started_at: string;
  stopped_at: string | null;
  initial_connection_state: string;
  state_transition_count: number;
  log_entry_count: number;
  disconnect_count: number;
  is_active: boolean;
}

export interface StateTransitionRecord {
  id: number;
  previous_state: string;
  current_state: string;
  portal: string | null;
  gateway: string | null;
  vpn_ip: string | null;
  timestamp: string;
}

export interface SessionDisconnectAnalysis {
  analyzed_log_count: number;
  analyzed_transition_count: number;
  truncated: boolean;
  events: import('$lib/types/analysis').DisconnectEvent[];
  stats: import('$lib/types/analysis').DisconnectStats;
}
