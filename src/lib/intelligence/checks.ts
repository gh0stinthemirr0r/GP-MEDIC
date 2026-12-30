import type { GpConnectionInfo, LogEntry } from '../types/index';

export type Result = 'pass' | 'warn' | 'fail' | 'unknown';
export type Check = {
  name: string;
  group: string;
  state: Result;
  detail: string;
  advice: string;
  evidence: string[];
};
export const states = { pass: 'Passed', warn: 'Warning', fail: 'Failed', unknown: 'Unmeasured' };
export const connectionLabels = {
  connected: 'Connected',
  disconnected: 'Disconnected',
  connecting: 'Connecting',
  reconnecting: 'Reconnecting',
  disconnecting: 'Disconnecting',
  not_installed: 'Client not found',
  service_only: 'Service only',
  unknown: 'Unknown',
};

// Report observations within the loaded window separately from current machine checks.
const patterns: [string, RegExp, string][] = [
  [
    'Service communication',
    /cannot connect to (?:pan )?service|unable to connect to (?:pan )?service|failed to connect to server at port:\s*4767/i,
    'Check the PanGPS service and local listener on TCP 4767. Ask IT to repair the signed client if the service is missing. Verify the app can read service status.',
  ],
  [
    'Portal access',
    /portal.{0,38}(?:unreachable|timed out|not responding)|failed to (?:connect to|retrieve) (?:the )?portal/i,
    'Check portal DNS and TCP 443 from this network. Complete captive portal access if required. Retry the portal refresh and verify configuration retrieval.',
  ],
  [
    'Sign-in & SAML',
    /(?:saml|kerberos|mfa|authentication|auth|login|sign.in|authoverride).{0,26}(?:failed|timeout|rejected|denied)|invalid authentication cookie|(?:auth|authentication) cookie expired|could not connect to the authentication server/i,
    'Compare portal and gateway timestamps with the identity provider, MFA challenge and system time. Use the approved sign-in flow and confirm both stages succeed.',
  ],
  [
    'Certificate validation',
    /certificate.{0,40}(?:expired|untrusted|invalid|mismatch|failed|not valid)|(?:invalid|expired|untrusted) certificate|ssl handshake failed|invalid_server_cert|<error>2064<\/error>/i,
    'Check system time, the certificate name and trusted issuer. Escalate expired or mismatched certificates to IT. Repeat TLS validation with the configured FQDN.',
  ],
  [
    'Tunnel stability',
    /(?:ipsec|tunnel|gateway|keep.?alive|rekey).{0,36}(?:fail|timeout|timed out|disconnect|unreachable|down)|fallback to ssl|reconnect(?:ing)? to gateway/i,
    'Correlate the event with sleep, Wi-Fi changes and gateway logs. Have the network team verify TCP 443 and any configured IPsec path. Recheck after a normal network transition.',
  ],
  [
    'DNS resolution',
    /(?:dns|name resolution|resolve host).{0,42}(?:fail|timeout|timed out|slow|nxdomain)|(?:failed|unable) to resolve|dns query took (?:[2-9]\d{2}|\d{4,})\s*ms|no such host is known|getaddrinfo.{0,90}11001/i,
    'Compare an approved internal name on the Windows resolver and assigned VPN DNS. Review suffixes and split DNS with IT. Repeat the same lookup after reconnecting.',
  ],
  [
    'Split routing',
    /(?:route|ttlmap).{0,30}(?:failed|error|conflict)|failed to (?:add|install) route|failed to apply domain exclusion/i,
    'Compare the destination, prefix, interface and metric before and after connecting. Ask IT to correct overlapping routes in policy, then retest the same resource.',
  ],
  [
    'HIP submission',
    /hip (?:check|report|submission|collection|upload).{0,32}(?:fail|denied|timeout|stale|rejected)|failed to (?:submit|send) hip/i,
    'Compare the last HIP submission with gateway receipt and check the required endpoint control. Resolve missing posture requirements, resubmit through GlobalProtect and verify access.',
  ],
  [
    'Network performance',
    /(?:packet loss (?:detected|exceeded)|high latency|excessive jitter|latency threshold exceeded)/i,
    'Compare packet loss, jitter and latency to the same approved host under equivalent network conditions. Separate ICMP filtering from service impact. Verify the application response after the change.',
  ],
  [
    'Configuration retrieval',
    /(?:download|retrieve|parse|cached).{0,32}config(?:uration)?.{0,28}(?:failed|tamper|invalid)|failed to (?:download|parse) (?:portal )?config|tampered (?:cached )?portal config/i,
    'Compare the portal response and assigned configuration before and after a refresh. Record the upgrade path. Ask IT to validate the managed package and repeat two refreshes.',
  ],
  [
    'Filtering platform',
    /(?:WFP|filtering platform).{0,30}(?:error|failed|blocked)|failed to (?:add|install) (?:a )?filter/i,
    'Review local filtering metadata and Windows firewall policy with the endpoint team. Match blocks to the actual app and incident time, then retest without disabling controls.',
  ],
  [
    'Resume & pre-logon',
    /(?:resume|sleep|wake|pre.?logon).{0,28}(?:fail|timeout|timed out)|failed to (?:resume|transition from pre.?logon)/i,
    'Compare Windows resume and sign-in events with the first service and agent events. Check computer certificates and assigned connection mode. Repeat a controlled sign-in or resume.',
  ],
  [
    'Adapter setup',
    /(?:virtual|pangp) adapter.{0,40}(?:failed|error|not set up|not found)|failed to (?:open|create) (?:tun|virtual adapter)/i,
    'Check Device Manager for the PANGP adapter and driver status. Have IT repair the managed package if needed. Confirm a tunnel address is assigned on reconnect.',
  ],
];

export function evaluate(info: GpConnectionInfo | null, entries: LogEntry[]): Check[] {
  const checks: Check[] = [];
  if (info) {
    const seen = info.state !== 'unknown' || !!info.detection_details,
      connected = info.state === 'connected';
    const add = (name: string, state: Result, detail: string, advice: string) =>
      checks.push({
        name,
        group: 'Endpoint',
        state: seen ? state : 'unknown',
        detail: seen ? detail : 'Waiting for endpoint data',
        advice,
        evidence: [],
      });
    add(
      'GlobalProtect client',
      info.gp_version ? 'pass' : info.state === 'not_installed' ? 'fail' : 'unknown',
      info.gp_version || 'Version unavailable',
      'Confirm the exact build in GlobalProtect About. Have IT verify the managed installation and package assignment.',
    );
    add(
      'PanGPS service',
      info.service_running ? 'pass' : 'fail',
      info.service_running ? 'Running' : 'Process not detected',
      'Check Services for PanGPS. Ask IT to start or repair the service if required. Repeat the check.',
    );
    add(
      'PanGPA agent',
      info.agent_running ? 'pass' : 'warn',
      info.agent_running ? 'Running' : 'Agent not detected',
      'Launch GlobalProtect in the signed-in user session and confirm the tray icon appears.',
    );
    add(
      'Connection state',
      connected ? 'pass' : info.state === 'unknown' ? 'unknown' : 'warn',
      info.state === 'unknown'
        ? 'Incomplete or conflicting connection evidence'
        : connectionLabels[info.state],
      'Compare registry state against the live tunnel adapter. Verify the connection mode and inspect the next service events.',
    );
    add(
      'Tunnel address',
      connected ? (info.vpn_ip ? 'pass' : 'warn') : 'unknown',
      connected ? info.vpn_ip || 'No assigned address detected' : 'No active tunnel',
      'Check the PANGP adapter and gateway address pool. Verify an address on the active tunnel.',
    );
    add(
      'Gateway selection',
      connected && info.gateway ? 'pass' : 'unknown',
      (connected && info.gateway) || 'No active gateway reported',
      'Confirm the configured gateway in GlobalProtect. Check the portal agent configuration and gateway selection logs.',
    );
    add(
      'VPN DNS servers',
      connected && info.dns_servers.length ? 'pass' : 'unknown',
      connected && info.dns_servers.length
        ? info.dns_servers.join(', ')
        : 'No active VPN resolver reported',
      'Confirm intended DNS policy with IT. Verify a known internal name using the resolver assigned to the tunnel.',
    );
  }
  for (const [name, rx, advice] of patterns) {
    const evidence = entries.filter((e) => rx.test(e.message)).map((e) => e.id);
    const n = evidence.length;
    checks.push({
      name,
      group: 'Log signals',
      state: n ? 'warn' : entries.length ? 'pass' : 'unknown',
      detail: n
        ? n + ' matching event' + (n > 1 ? 's' : '')
        : entries.length
          ? 'No matching signal in loaded events'
          : 'No events loaded',
      advice,
      evidence,
    });
  }
  return checks.sort(
    (a, b) =>
      ['fail', 'warn', 'unknown', 'pass'].indexOf(a.state) -
      ['fail', 'warn', 'unknown', 'pass'].indexOf(b.state),
  );
}

export function summary(checks: Check[]) {
  const counts = { pass: 0, warn: 0, fail: 0, unknown: 0 };
  for (const c of checks) counts[c.state]++;
  return counts;
}
