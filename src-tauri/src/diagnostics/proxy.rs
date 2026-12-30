use super::probe;
use serde::{Deserialize, Serialize};
use winreg::{enums::HKEY_CURRENT_USER, RegKey};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyConfig {
    pub winhttp: WinHttpProxyInfo,
    pub wininet: WinInetProxyInfo,
    pub env_vars: EnvProxyInfo,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct WinHttpProxyInfo {
    pub proxy_server: Option<String>,
    pub bypass_list: Option<String>,
    pub pac_url: Option<String>,
    pub auto_detect: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct WinInetProxyInfo {
    pub enabled: bool,
    pub proxy_server: Option<String>,
    pub bypass_list: Option<String>,
    pub pac_url: Option<String>,
    pub auto_detect: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvProxyInfo {
    pub http_proxy: Option<String>,
    pub https_proxy: Option<String>,
    pub no_proxy: Option<String>,
}

// Proxy URLs may contain usernames, passwords or signed query strings.
// Do not pass those values on to the desktop UI or into an exported report.
fn safe_value(raw: &str) -> Option<String> {
    let value = raw.trim();
    if value.is_empty() {
        return None;
    }
    if value.contains('@') || value.to_ascii_lowercase().contains("%40") {
        return Some("[proxy credentials redacted]".into());
    }
    Some(value.split(['?', '#']).next().unwrap_or_default().into())
}

pub async fn detect_proxy_config() -> Result<ProxyConfig, String> {
    let output = probe::run("netsh.exe", &["winhttp", "show", "proxy"], &[], 10).await?;
    let mut warnings = vec![];
    let mut winhttp = WinHttpProxyInfo::default();
    for line in output.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        match key.trim() {
            "Proxy Server(s)" | "Proxy Server" => winhttp.proxy_server = safe_value(value),
            "Bypass List" => winhttp.bypass_list = safe_value(value),
            _ => {}
        }
    }
    if winhttp.proxy_server.is_none() && !output.contains("Direct access") {
        warnings.push(
            "Windows returned an unrecognized WinHTTP configuration. Verify proxy policy locally."
                .into(),
        );
    }
    let root = RegKey::predef(HKEY_CURRENT_USER);
    let settings = root
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Internet Settings")
        .map_err(|_| "Cannot read current-user Internet Settings.")?;
    let entry = |name: &str| {
        settings
            .get_value::<String, _>(name)
            .ok()
            .and_then(|value| safe_value(&value))
    };
    let wininet = WinInetProxyInfo {
        enabled: settings.get_value::<u32, _>("ProxyEnable").unwrap_or(0) == 1,
        proxy_server: entry("ProxyServer"),
        bypass_list: entry("ProxyOverride"),
        pac_url: entry("AutoConfigURL"),
        auto_detect: settings
            .open_subkey("Connections")
            .and_then(|k| k.get_raw_value("DefaultConnectionSettings"))
            .is_ok_and(|v| v.bytes.get(8).is_some_and(|byte| byte & 8 != 0)),
    };
    let environment = |key| std::env::var(key).ok().and_then(|value| safe_value(&value));
    let env_vars = EnvProxyInfo {
        http_proxy: environment("HTTP_PROXY"),
        https_proxy: environment("HTTPS_PROXY"),
        no_proxy: environment("NO_PROXY"),
    };
    if winhttp.proxy_server.is_some() || wininet.enabled || env_vars.https_proxy.is_some() {
        warnings.push("Compare the service and user proxy policies for the portal, gateway and SAML identity provider.".into());
    }
    if wininet.pac_url.is_some() || wininet.auto_detect {
        warnings.push(
            "Check proxy discovery and PAC availability during sign-in and after network changes."
                .into(),
        );
    }
    Ok(ProxyConfig {
        winhttp,
        wininet,
        env_vars,
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keeps_ports_and_masks_embedded_credentials() {
        assert_eq!(safe_value("proxy:8080").as_deref(), Some("proxy:8080"));
        assert!(!safe_value("http://user:secret@proxy:80")
            .unwrap()
            .contains("secret"));
        assert_eq!(
            safe_value("https://a/pac?q=secret").as_deref(),
            Some("https://a/pac")
        );
    }
}
