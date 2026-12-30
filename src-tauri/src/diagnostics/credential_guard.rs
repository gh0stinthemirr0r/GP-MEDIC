use super::probe;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CredentialGuardInfo {
    pub credential_guard_enabled: bool,
    pub device_guard_enabled: bool,
    pub virtualization_based_security: bool,
    pub windows_hello_configured: bool,
    pub warnings: Vec<String>,
}

pub async fn detect_credential_guard() -> Result<CredentialGuardInfo, String> {
    probe::powershell(r#"
        $dg = Get-CimInstance -ClassName Win32_DeviceGuard -Namespace root\Microsoft\Windows\DeviceGuard
        if (!$dg) { throw 'Windows Device Guard state is unavailable.' }
        $hello = & "$env:SystemRoot\System32\dsregcmd.exe" /status |
            Select-String '^\s*NgcSet\s*:\s*(YES|NO)\s*$' | Select-Object -First 1
        if (!$hello) { throw 'Windows Hello enrollment could not be verified in this user context.' }
        $warnings = @()
        if ($dg.SecurityServicesRunning -contains 1) {
            $warnings += 'Credential Guard is active. Confirm the configured SSO method with the identity team before attributing a sign-in failure.'
        }
        @{
            virtualization_based_security=($dg.VirtualizationBasedSecurityStatus -eq 2)
            credential_guard_enabled=($dg.SecurityServicesRunning -contains 1)
            device_guard_enabled=($dg.SecurityServicesRunning -contains 2)
            windows_hello_configured=($hello.Matches[0].Groups[1].Value -eq 'YES')
            warnings=$warnings
        } | ConvertTo-Json -Compress
    "#,&[],15).await
}
