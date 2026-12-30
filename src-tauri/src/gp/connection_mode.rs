use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum GpConnectMethod {
    PreLogon,
    UserLogon,
    OnDemand,
    AlwaysOn,
    Unknown,
}

impl GpConnectMethod {
    pub fn detect() -> Self {
        let reg_path = r"SOFTWARE\Palo Alto Networks\GlobalProtect\PanSetup";
        let Ok(key) =
            winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE).open_subkey(reg_path)
        else {
            return Self::Unknown;
        };
        let method = key.get_value::<String, _>("ConnectMethod").ok();
        let prelogon = key.get_value::<String, _>("Prelogon").ok().or_else(|| {
            key.get_value::<u32, _>("Prelogon")
                .ok()
                .map(|n| n.to_string())
        });
        Self::from_settings(method.as_deref(), prelogon.as_deref())
    }

    // PanSetup\Prelogon is a flag, and a disabled value is still present.
    // https://docs.paloaltonetworks.com/globalprotect/administration/globalprotect-quick-configs/user-initiated-pre-logon-connection
    fn from_settings(method: Option<&str>, prelogon: Option<&str>) -> Self {
        match method
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "pre-logon" | "prelogon" => Self::PreLogon,
            "user-logon" | "userlogon" => Self::UserLogon,
            "on-demand" | "ondemand" => Self::OnDemand,
            "always-on" | "alwayson" => Self::AlwaysOn,
            _ if prelogon.map(str::trim) == Some("1") => Self::PreLogon,
            _ => Self::Unknown,
        }
    }

    pub fn troubleshooting_notes(&self) -> &'static str {
        match self {
            Self::PreLogon => "Pre-logon mode uses machine certificate for auth before user login. \
                Issues often relate to machine cert enrollment, computer account permissions, or \
                GP config not specifying pre-logon tunnel settings.",
            Self::UserLogon => "User-logon mode auto-connects after login. Issues may include \
                SSO token acquisition timing, credential availability, or policy preventing auto-connect.",
            Self::OnDemand => "On-demand mode requires manual connection. If the user reports \
                'it connected yesterday but not today,' check if GP portal/gateway changed the \
                connect method policy.",
            Self::AlwaysOn => "Always-on mode should automatically reconnect after any disruption. \
                If not reconnecting, check for network-level issues, credential expiry, or HIP \
                non-compliance preventing reconnection.",
            Self::Unknown => "Could not determine GP connect method. Check portal configuration.",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::GpConnectMethod;
    use super::GpConnectMethod::*;

    #[test]
    fn only_an_enabled_prelogon_flag_is_positive_evidence() {
        for flag in [None, Some("0"), Some(""), Some("unrecognized")] {
            assert_eq!(GpConnectMethod::from_settings(None, flag), Unknown);
        }
        assert_eq!(GpConnectMethod::from_settings(None, Some(" 1 ")), PreLogon);
        assert_eq!(
            GpConnectMethod::from_settings(Some("On-Demand"), Some("0")),
            OnDemand
        );
        assert_eq!(serde_json::to_string(&PreLogon).unwrap(), "\"pre_logon\"");
    }
}
