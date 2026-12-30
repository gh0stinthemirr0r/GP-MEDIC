use crate::services::event_bus::EventBus;
use crate::services::session_recorder::SessionRecorder;
use chrono::Utc;
use serde::Serialize;
use std::collections::BTreeSet;
use std::io;
use std::mem::size_of;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::sync::Arc;
use std::time::Duration;
use windows::core::PWSTR;
use windows::Win32::Foundation::{ERROR_BUFFER_OVERFLOW, ERROR_NO_DATA};
use windows::Win32::NetworkManagement::IpHelper::{
    GetAdaptersAddresses, GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_SKIP_ANYCAST,
    GAA_FLAG_SKIP_MULTICAST, IF_TYPE_SOFTWARE_LOOPBACK, IP_ADAPTER_ADDRESSES_LH,
};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Networking::WinSock::{
    IpDadStatePreferred, AF_INET, AF_INET6, AF_UNSPEC, SOCKADDR_IN, SOCKADDR_IN6, SOCKET_ADDRESS,
};

#[derive(Debug, Clone, Serialize, Default)]
pub struct Adapter {
    pub name: String,
    pub description: String,
    pub ip_addresses: Vec<String>,
    pub mac_address: Option<String>,
    pub is_up: bool,
    pub dns_servers: Vec<String>,
    pub dns_suffix: Option<String>,
    pub gateways: Vec<String>,
    pub mtu: u32,
}

/// Read both address families in one call. Run this on a blocking worker.
/// https://learn.microsoft.com/windows/win32/api/iphlpapi/nf-iphlpapi-getadaptersaddresses
pub fn read_adapters() -> io::Result<Vec<Adapter>> {
    let mut size = 15 * 1024u32;
    let flags = GAA_FLAG_INCLUDE_GATEWAYS | GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST;
    // An interface can appear between sizing and reading. Retry with a bounded
    // allocation, and keep the snapshot aligned for all of the API's structures.
    for _ in 0..3 {
        if size == 0 || size > 16 * 1024 * 1024 {
            return Err(io::Error::other("Unexpected adapter snapshot size"));
        }
        let count = (size as usize).div_ceil(size_of::<IP_ADAPTER_ADDRESSES_LH>());
        let mut storage = vec![IP_ADAPTER_ADDRESSES_LH::default(); count];
        let first = storage.as_mut_ptr();
        // SAFETY: 'storage' owns at least 'size' writable bytes until after traversal.
        // Each list/pointer returned on success is owned by this single allocation.
        let code = unsafe {
            GetAdaptersAddresses(AF_UNSPEC.0.into(), flags, None, Some(first), &mut size)
        };
        match code {
            0 => return Ok(unsafe { copy_interfaces(first) }),
            n if n == ERROR_NO_DATA.0 => return Ok(Vec::new()),
            n if n == ERROR_BUFFER_OVERFLOW.0 => continue,
            n => return Err(io::Error::from_raw_os_error(n as i32)),
        }
    }
    Err(io::Error::other("Adapter list changed during enumeration"))
}

/// Requires the live, successful GetAdaptersAddresses buffer.
unsafe fn copy_interfaces(mut next: *mut IP_ADAPTER_ADDRESSES_LH) -> Vec<Adapter> {
    let mut result = Vec::new();
    while let Some(row) = next.as_ref() {
        next = row.Next;
        if row.IfType == IF_TYPE_SOFTWARE_LOOPBACK {
            continue;
        }
        let mac_address = row
            .PhysicalAddress
            .get(..row.PhysicalAddressLength as usize)
            .filter(|bytes| !bytes.is_empty())
            .map(|bytes| {
                bytes
                    .iter()
                    .map(|b| format!("{b:02X}"))
                    .collect::<Vec<_>>()
                    .join(":")
            });
        let mut adapter = Adapter {
            name: wide(row.FriendlyName).unwrap_or_default(),
            description: wide(row.Description).unwrap_or_default(),
            mac_address,
            is_up: row.OperStatus == IfOperStatusUp,
            dns_suffix: wide(row.DnsSuffix),
            mtu: row.Mtu,
            ..Adapter::default()
        };
        let mut item = row.FirstUnicastAddress;
        while let Some(ip) = item.as_ref() {
            // Exclude tentative, duplicate, invalid and deprecated addresses.
            if ip.DadState == IpDadStatePreferred {
                adapter.ip_addresses.extend(address(ip.Address));
            }
            item = ip.Next;
        }
        let mut item = row.FirstDnsServerAddress;
        while let Some(dns) = item.as_ref() {
            adapter.dns_servers.extend(address(dns.Address));
            item = dns.Next;
        }
        let mut item = row.FirstGatewayAddress;
        while let Some(gateway) = item.as_ref() {
            adapter.gateways.extend(address(gateway.Address));
            item = gateway.Next;
        }
        result.push(adapter);
    }
    result
}

/// Requires a nullable UTF-16 string in the live Windows snapshot.
unsafe fn wide(value: PWSTR) -> Option<String> {
    if value.is_null() {
        return None;
    }
    value.to_string().ok().filter(|text| !text.is_empty())
}

/// Requires a socket pointer into the live Windows snapshot. Check length
/// before interpreting the address family and its corresponding structure.
unsafe fn address(addr: SOCKET_ADDRESS) -> Option<String> {
    let length = usize::try_from(addr.iSockaddrLength).ok()?;
    if addr.lpSockaddr.is_null() || length < size_of::<u16>() {
        return None;
    }
    match (*addr.lpSockaddr).sa_family {
        AF_INET if length >= size_of::<SOCKADDR_IN>() => {
            let v4 = addr.lpSockaddr.cast::<SOCKADDR_IN>();
            Some(Ipv4Addr::from((*v4).sin_addr.S_un.S_addr.to_ne_bytes()).to_string())
        }
        AF_INET6 if length >= size_of::<SOCKADDR_IN6>() => {
            let v6 = addr.lpSockaddr.cast::<SOCKADDR_IN6>();
            Some(Ipv6Addr::from((*v6).sin6_addr.u.Byte).to_string())
        }
        _ => None,
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct NetworkChangeEvent {
    pub change_type: String,
    pub description: String,
    pub old_value: Option<String>,
    pub new_value: Option<String>,
    pub timestamp: String,
}

/// Compare sets, since the Windows enumeration order can change between polls.
/// No location permission, SSID, MAC address or external probe is required.
#[derive(Debug, Default, PartialEq)]
struct NetworkState {
    interfaces: BTreeSet<String>,
    gateways: BTreeSet<String>,
    dns: BTreeSet<String>,
}

impl NetworkState {
    fn from_adapters(adapters: Vec<Adapter>) -> Self {
        let mut state = Self::default();
        for adapter in adapters.into_iter().filter(|a| a.is_up) {
            state.interfaces.insert(adapter.name);
            state.gateways.extend(adapter.gateways);
            state.dns.extend(adapter.dns_servers);
        }
        state
    }

    fn changes(&self, next: &Self) -> Vec<NetworkChangeEvent> {
        let values = |items: &BTreeSet<String>| {
            (!items.is_empty()).then(|| items.iter().cloned().collect::<Vec<_>>().join(", "))
        };
        [
            (
                "interfaces",
                "Active interfaces",
                &self.interfaces,
                &next.interfaces,
            ),
            (
                "default_gateway",
                "Configured gateways",
                &self.gateways,
                &next.gateways,
            ),
            ("dns", "DNS servers", &self.dns, &next.dns),
        ]
        .into_iter()
        .filter(|(_, _, before, after)| before != after)
        .map(|(key, label, before, after)| {
            let old_value = values(before);
            let new_value = values(after);
            NetworkChangeEvent {
                change_type: format!(
                    "{key}_{}",
                    if after.is_empty() {
                        "removed"
                    } else {
                        "change"
                    }
                ),
                description: format!(
                    "{} changed from {} to {}",
                    label,
                    old_value.as_deref().unwrap_or("none"),
                    new_value.as_deref().unwrap_or("none")
                ),
                old_value,
                new_value,
                timestamp: Utc::now().to_rfc3339(),
            }
        })
        .collect()
    }
}

pub struct NetworkWatcher {
    event_bus: EventBus,
    session_recorder: Arc<SessionRecorder>,
}

impl NetworkWatcher {
    pub fn new(event_bus: EventBus, session_recorder: Arc<SessionRecorder>) -> Self {
        Self {
            event_bus,
            session_recorder,
        }
    }

    pub async fn start(&self) {
        let mut interval = tokio::time::interval(Duration::from_secs(5));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut previous: Option<NetworkState> = None;
        loop {
            interval.tick().await;
            let current = match tokio::task::spawn_blocking(read_adapters).await {
                Ok(Ok(adapters)) => NetworkState::from_adapters(adapters),
                // A failed snapshot is not evidence of a disconnect.
                Ok(Err(error)) => {
                    tracing::warn!(%error, "Adapter snapshot unavailable");
                    continue;
                }
                Err(error) => {
                    tracing::error!(%error, "Adapter worker failed");
                    continue;
                }
            };
            if let Some(before) = previous.as_ref() {
                for change in before.changes(&current) {
                    self.event_bus.emit("gp://network-change", &change);
                    self.session_recorder.record_network_change(&change).await;
                }
            }
            previous = Some(current);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_addresses_are_well_formed() {
        for adapter in read_adapters().unwrap() {
            for ip in adapter
                .ip_addresses
                .iter()
                .chain(&adapter.dns_servers)
                .chain(&adapter.gateways)
            {
                assert!(ip.parse::<std::net::IpAddr>().is_ok());
            }
        }
    }

    #[test]
    fn enumerate_order_does_not_generate_false_changes() {
        let a = Adapter {
            name: "Wi-Fi".into(),
            is_up: true,
            gateways: vec!["192.0.2.1".into()],
            ..Default::default()
        };
        let b = Adapter {
            name: "Ethernet".into(),
            is_up: true,
            ..Default::default()
        };
        let old = NetworkState::from_adapters(vec![a.clone(), b.clone()]);
        let reordered = NetworkState::from_adapters(vec![b.clone(), a]);
        assert!(old.changes(&reordered).is_empty());
        let changes = old.changes(&NetworkState::from_adapters(vec![b]));
        assert_eq!(changes.len(), 2);
        assert_eq!(changes[1].change_type, "default_gateway_removed");
    }
}
