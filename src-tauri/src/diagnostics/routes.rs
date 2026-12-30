use super::probe;
use crate::models::diagnostic::*;
use chrono::Utc;
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    net::Ipv4Addr,
};

#[derive(Deserialize)]
struct WindowsRoute {
    prefix: String,
    next_hop: Ipv4Addr,
    address: String,
    interface: String,
    description: String,
    route_metric: u32,
    interface_metric: u32,
}

impl WindowsRoute {
    fn into_entry(self) -> Result<RouteEntry, String> {
        let (destination, prefix) = self.prefix.split_once('/').ok_or("Missing route prefix.")?;
        let destination = destination
            .parse::<Ipv4Addr>()
            .map_err(|_| "Invalid IPv4 route.")?;
        let bits = prefix
            .parse::<u32>()
            .ok()
            .filter(|n| *n <= 32)
            .ok_or("Invalid route prefix length.")?;
        let netmask = u32::MAX.checked_shl(32 - bits).unwrap_or(0);
        let description = self.description.to_ascii_lowercase();
        // Private LAN addresses do not identify a tunnel. Use the driver description
        // associated with the route's interface index, even for on-link routes.
        let is_gp_route = ["pangp", "globalprotect", "palo alto networks"]
            .iter()
            .any(|name| description.contains(name));
        Ok(RouteEntry {
            destination: destination.to_string(),
            netmask: Ipv4Addr::from(netmask).to_string(),
            gateway: if self.next_hop.is_unspecified() {
                "On-link".into()
            } else {
                self.next_hop.to_string()
            },
            interface_addr: self.address,
            interface_name: Some(self.interface),
            metric: self.route_metric.saturating_add(self.interface_metric),
            is_gp_route,
        })
    }
}

pub async fn capture_route_table(vpn_context: VpnContext) -> Result<RouteAnalysisResult, String> {
    let data: Vec<WindowsRoute> = probe::powershell(include_str!("routes.ps1"), &[], 20).await?;
    let mut routes = data
        .into_iter()
        .map(WindowsRoute::into_entry)
        .collect::<Result<Vec<_>, _>>()?;
    if routes.is_empty() {
        return Err("Windows returned no active IPv4 routes.".into());
    }
    routes.sort_by_key(|r| r.metric);
    let gp_route_count = routes.iter().filter(|r| r.is_gp_route).count();
    let gateway = |gp| {
        routes
            .iter()
            .find(|r| r.netmask == "0.0.0.0" && r.is_gp_route == gp)
            .map(|r| r.gateway.clone())
    };
    Ok(RouteAnalysisResult {
        default_gateway: gateway(false),
        vpn_gateway: gateway(true),
        conflicts: detect_route_conflicts(&routes),
        system_route_count: routes.len() - gp_route_count,
        routes,
        gp_route_count,
        vpn_context,
        timestamp: Utc::now(),
    })
}

fn detect_route_conflicts(routes: &[RouteEntry]) -> Vec<RouteConflict> {
    // Multiple default routes are normal on a full tunnel. Restrict the finding
    // to competing routes where the non-GP interface may win for the same prefix.
    let mut by_prefix = BTreeMap::<_, [Option<&RouteEntry>; 2]>::new();
    for route in routes {
        let Ok(ip) = route.destination.parse::<Ipv4Addr>() else {
            continue;
        };
        if ip.is_multicast() || ip.is_broadcast() || ip.is_link_local() {
            continue;
        }
        let key = (&route.destination, &route.netmask);
        let best = &mut by_prefix.entry(key).or_default()[route.is_gp_route as usize];
        if best.is_none_or(|r| r.metric > route.metric) {
            *best = Some(route);
        }
    }

    by_prefix.into_iter().filter_map(|((addr,mask),group)| {
        let [Some(system),Some(gp)] = group else {return None};
        if system.metric > gp.metric { return None }
        Some(RouteConflict {
            destination:format!("{addr}/{mask}"),
            gp_route:gp.clone(),
            system_route:system.clone(),
            description:format!(
                "System metric {} is at or below the GP metric {}. Check the expected interface against split-tunnel policy.",
                system.metric,gp.metric
            ),
        })
    }).collect()
}

pub fn diff_routes(before: &RouteAnalysisResult, after: &RouteAnalysisResult) -> Vec<String> {
    let keys = |snapshot: &RouteAnalysisResult| {
        snapshot
            .routes
            .iter()
            .map(|r| {
                format!(
                    "{}/{} via {} on {} (metric {})",
                    r.destination, r.netmask, r.gateway, r.interface_addr, r.metric
                )
            })
            .collect::<BTreeSet<_>>()
    };
    let old = keys(before);
    let new = keys(after);
    new.difference(&old)
        .map(|route| format!("+ {route}"))
        .chain(old.difference(&new).map(|route| format!("- {route}")))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(prefix: &str, description: &str, interface_metric: u32) -> RouteEntry {
        WindowsRoute {
            prefix: prefix.into(),
            next_hop: Ipv4Addr::UNSPECIFIED,
            address: "10.1.2.3".into(),
            interface: "Ethernet".into(),
            description: description.into(),
            route_metric: 3,
            interface_metric,
        }
        .into_entry()
        .unwrap()
    }

    #[test]
    fn route_ownership_and_masks_come_from_windows() {
        assert!(!entry("10.0.0.0/8", "Intel Ethernet", 5).is_gp_route);
        let gp = entry("0.0.0.0/0", "PANGP Virtual Ethernet Adapter", 10);
        assert!(gp.is_gp_route);
        assert_eq!(gp.metric, 13);
        assert_eq!(gp.netmask, "0.0.0.0");
        assert_eq!(gp.gateway, "On-link");
        assert_eq!(entry("10.0.0.1/32", "LAN", 0).netmask, "255.255.255.255");
    }

    #[test]
    fn only_competing_prefixes_with_a_possible_non_gp_winner_are_flagged() {
        let gp = entry("10.0.0.0/8", "GlobalProtect", 5);
        let mut routes = vec![
            gp,
            entry("10.0.0.0/8", "LAN", 6),
            entry("10.0.0.0/16", "LAN", 1),
        ];
        assert!(detect_route_conflicts(&routes).is_empty());
        routes.push(entry("10.0.0.0/8", "LAN", 4));
        assert_eq!(detect_route_conflicts(&routes).len(), 1);
    }

    #[cfg(windows)]
    #[tokio::test]
    #[ignore = "requires Windows NetTCPIP and NetAdapter services"]
    async fn local_route_inventory() {
        let data = capture_route_table(VpnContext::Unknown).await.unwrap();
        assert!(!data.routes.is_empty());
    }
}
