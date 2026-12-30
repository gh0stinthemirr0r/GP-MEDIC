export type HealthGrade = 'Excellent' | 'Good' | 'Fair' | 'Poor' | 'Critical';
export type HealthTrend = 'Improving' | 'Stable' | 'Degrading';

export interface ComponentScore {
  name: string;
  score: number;
  weight: number;
  status: string; // "healthy" | "degraded" | "critical"
  detail: string;
}

export interface HealthComponents {
  uptime: ComponentScore;
  latency_stability: ComponentScore;
  keepalive_rate: ComponentScore;
  route_consistency: ComponentScore;
  dns_reliability: ComponentScore;
  reconnect_frequency: ComponentScore;
}

export interface HealthScore {
  overall: number;
  grade: HealthGrade;
  components: HealthComponents;
  timestamp: string;
  trend: HealthTrend;
}

export interface MonitorAlert {
  metric: string;
  message: string;
  severity: string;
  value: number;
  threshold: number;
  timestamp: string;
}

export interface NetworkChangeEvent {
  change_type: string;
  description: string;
  old_value: string | null;
  new_value: string | null;
  timestamp: string;
}

export interface MetricPoint {
  timestamp: string;
  value: number;
}
