use super::probe;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PangpAdapterInfo {
    pub found: bool,
    pub name: String,
    pub description: String,
    pub status: String,
    pub driver_version: Option<String>,
    pub driver_date: Option<String>,
    pub mac_address: Option<String>,
    pub ip_addresses: Vec<String>,
    pub mtu: Option<u32>,
    pub device_error_code: Option<u32>,
    pub device_error_message: Option<String>,
    pub warnings: Vec<String>,
}

pub async fn inspect_pangp_adapter() -> Result<PangpAdapterInfo, String> {
    let adapter: Option<PangpAdapterInfo> =
        probe::powershell(include_str!("pangp_adapter.ps1"), &[], 20).await?;
    let Some(mut info) = adapter else {
        return Ok(PangpAdapterInfo {
            found:false, name:String::new(),description:String::new(),status:"Not present".into(),
            driver_version:None,driver_date:None,mac_address:None,ip_addresses:vec![],
            mtu:None,device_error_code:None,device_error_message:None,
            warnings:vec!["No PANGP adapter found. Check Device Manager and the installed GlobalProtect components.".into()]
        });
    };
    if let Some(code) = info.device_error_code.filter(|code| *code != 0) {
        let message = match code {
            1 => "Device not configured",
            10 => "Device cannot start",
            22 => "Device disabled",
            28 => "Drivers missing",
            31 => "Windows cannot load drivers",
            _ => "Review device status",
        };
        info.device_error_message = Some(message.into());
        info.warnings
            .push(format!("Device Manager code {code} · {message}"));
    }
    if info.status != "Up" {
        info.warnings.push(format!(
            "Adapter state is {}. An inactive adapter can be expected outside a VPN session.",
            info.status
        ));
    } else if info.ip_addresses.is_empty() {
        info.warnings
            .push("Adapter is up without an assigned address. Check tunnel IP allocation.".into());
    }
    Ok(info)
}
