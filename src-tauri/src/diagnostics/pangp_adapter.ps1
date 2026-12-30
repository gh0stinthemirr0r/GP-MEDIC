$adapter = Get-NetAdapter -IncludeHidden | Where-Object {
    $_.InterfaceDescription -match 'pangp|palo alto networks|globalprotect'
} | Sort-Object @{Expression={$_.Status -eq 'Up'};Descending=$true} | Select-Object -First 1
if (!$adapter) { 'null'; return }

$device = Get-CimInstance Win32_NetworkAdapter -Filter "InterfaceIndex=$([int]$adapter.ifIndex)" |
    Select-Object -First 1
$ips = @(Get-NetIPAddress -InterfaceIndex $adapter.ifIndex -ErrorAction SilentlyContinue |
    Where-Object { $_.AddressState -eq 'Preferred' } | Select-Object -ExpandProperty IPAddress)
@{
    found=$true
    name=$adapter.Name
    description=$adapter.InterfaceDescription
    status=[string]$adapter.Status
    driver_version=$adapter.DriverVersion
    driver_date=[string]$adapter.DriverDate
    mac_address=$adapter.MacAddress
    ip_addresses=$ips
    mtu=$adapter.MtuSize
    device_error_code=$device.ConfigManagerErrorCode
    warnings=@()
} | ConvertTo-Json -Depth 3 -Compress
