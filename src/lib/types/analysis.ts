export type DisconnectCause =
  | 'IdleTimeout'
  | 'CredentialExpiry'
  | 'NetworkChange'
  | 'SleepWakeFailure'
  | 'GatewayUnreachable'
  | 'AdminDisconnect'
  | 'HipFailure'
  | 'KeepaliveFailure'
  | 'TunnelRekeyFailure'
  | 'UserInitiated'
  | 'Unknown';

export interface DisconnectEvent {
  timestamp: string;
  cause: DisconnectCause;
  confidence: number;
  contributing_logs: string[];
  description: string;
  duration_connected_secs: number | null;
}

export interface DisconnectStats {
  total_disconnects: number;
  by_cause: [string, number][];
  mtbf_secs: number | null;
  clusters: DisconnectCluster[];
}

export interface DisconnectCluster {
  start: string;
  end: string;
  count: number;
  primary_cause: string;
}

export type LogSource = 'pan_gpa' | 'pan_gps' | 'pan_gp_hip' | 'windows_event' | 'system';
