use super::probe;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NicPowerSettings {
    pub adapter_name: String,
    pub allow_power_off: bool,
    pub allow_wake: bool,
    pub allow_magic_packet_wake: bool,
    pub is_gp_adapter: bool,
    pub warning: Option<String>,
}

pub async fn check_nic_power_management() -> Result<Vec<NicPowerSettings>, String> {
    probe::powershell(r#"
        $adapters = @(Get-NetAdapterPowerManagement | ForEach-Object {
            $warning = $null
            $power = $_.AllowComputerToTurnOffDevice
            if ($power -eq 'Enabled') {
                $warning = 'Correlate network changes with sleep and resume timestamps.'
            } elseif ($power -ne 'Disabled') {
                $warning = 'This driver does not report a power-off policy.'
            }
            @{
                adapter_name=$_.Name
                allow_power_off=($power -eq 'Enabled')
                allow_wake=($_.WakeOnPattern -eq 'Enabled')
                allow_magic_packet_wake=($_.WakeOnMagicPacket -eq 'Enabled')
                is_gp_adapter=($_.InterfaceDescription -match 'pangp|palo alto networks|globalprotect')
                warning=$warning
            }
        })
        if (!$adapters.Count) { throw 'No adapters reported a power-management policy.' }
        ConvertTo-Json -InputObject $adapters -Depth 3 -Compress
    "#,&[],15).await
}
