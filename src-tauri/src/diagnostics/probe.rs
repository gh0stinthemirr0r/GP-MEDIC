//! Common execution boundary for the local Windows diagnostic tools.
//! Only static scripts are accepted. Dynamic values travel as environment data.
use serde::de::DeserializeOwned;
use std::{net::IpAddr, path::PathBuf, process::Stdio, time::Duration};
use tokio::{io::AsyncReadExt, process::Command, sync::Semaphore, time::timeout};

static PROBES: Semaphore = Semaphore::const_new(4);
const MAX_OUTPUT: u64 = 8 * 1024 * 1024;

pub fn check_host(host: &str) -> Result<(), String> {
    let name = host.strip_suffix('.').unwrap_or(host);
    if host.parse::<IpAddr>().is_ok() {
        return Ok(());
    }
    if name.len() > 253
        || name.is_empty()
        || name.bytes().all(|c| c.is_ascii_digit() || c == b'.')
        || !name.split('.').all(|part| {
            !part.is_empty()
                && part.len() <= 63
                && !part.starts_with('-')
                && !part.ends_with('-')
                && part.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
        })
    {
        return Err("Enter one DNS name or IP address without a scheme, path or port.".into());
    }
    Ok(())
}

pub async fn powershell<T: DeserializeOwned>(
    script: &'static str,
    env: &[(&str, &str)],
    seconds: u64,
) -> Result<T, String> {
    const PRELUDE: &str = r#"
        $ErrorActionPreference = 'Stop'
        $ProgressPreference = 'SilentlyContinue'
        $WarningPreference = 'SilentlyContinue'
        [Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
    "#;
    let command = format!("{PRELUDE}\n{script}");
    let output = run(
        r"WindowsPowerShell\v1.0\powershell.exe",
        &[
            "-NoLogo",
            "-NonInteractive",
            "-NoProfile",
            "-Command",
            &command,
        ],
        env,
        seconds,
    )
    .await?;
    serde_json::from_str(&output)
        .map_err(|err| format!("Cannot decode Windows probe output ({err})."))
}

pub async fn run(
    tool: &'static str,
    args: &[&str],
    env: &[(&str, &str)],
    seconds: u64,
) -> Result<String, String> {
    let _permit = timeout(Duration::from_secs(12), PROBES.acquire())
        .await
        .map_err(|_| "Diagnostics busy. Retry after the current probes finish.")?
        .map_err(|_| "Diagnostics unavailable.")?;
    let exe = PathBuf::from(
        std::env::var_os("SystemRoot").ok_or("Windows system directory unavailable.")?,
    )
    .join("System32")
    .join(tool);
    let mut cmd = Command::new(exe);
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    let mut child = cmd
        .args(args)
        .envs(env.iter().copied())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|err| format!("Cannot start {tool} ({err})."))?;
    let mut stdout = child
        .stdout
        .take()
        .ok_or("No output stream.")?
        .take(MAX_OUTPUT + 1);
    let mut stderr = child.stderr.take().ok_or("No error stream.")?.take(65536);
    let mut output = Vec::new();
    let mut errors = Vec::new();

    // Drain both pipes concurrently. On timeout or excess output, drop and kill
    // the child rather than leaving a blocked worker behind.
    let work = async {
        tokio::try_join!(
            stdout.read_to_end(&mut output),
            stderr.read_to_end(&mut errors)
        )
        .map_err(|err| err.to_string())?;
        if output.len() as u64 > MAX_OUTPUT || errors.len() >= 65536 {
            return Err("Windows probe exceeded its output limit.".to_string());
        }
        let status = child.wait().await.map_err(|err| err.to_string())?;
        if !status.success() {
            let diagnostic =
                String::from_utf8_lossy(if errors.is_empty() { &output } else { &errors });
            let detail: String = diagnostic
                .trim()
                .lines()
                .next()
                .unwrap_or("")
                .chars()
                .take(320)
                .collect();
            return Err(format!("Windows probe failed ({status}). {detail}"));
        }
        Ok(String::from_utf8_lossy(&output).to_string())
    };
    timeout(Duration::from_secs(seconds), work)
        .await
        .map_err(|_| format!("Windows probe timed out after {seconds} seconds."))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_single_names_or_addresses() {
        for host in [
            "localhost",
            "vpn-2.company.test.",
            "10.1.2.3",
            "2001:db8::1",
        ] {
            assert!(check_host(host).is_ok(), "{host}");
        }
        for host in [
            "",
            ".bad",
            "vpn..test",
            "a b",
            "-bad",
            "999.0.0.1",
            "vpn:443",
            "https://vpn/",
            "a@b",
            "a'b",
            "vpn\n",
            "*.example.org",
        ] {
            assert!(check_host(host).is_err(), "{host}");
        }
        assert!(check_host(&"a".repeat(64)).is_err());
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn data_is_never_evaluated_as_powershell() {
        let data = "$env:USERNAME; 'quoted' + 1";
        let actual: String = powershell("$env:GP_TEST | ConvertTo-Json", &[("GP_TEST", data)], 10)
            .await
            .unwrap();
        assert_eq!(actual, data);
    }
}
