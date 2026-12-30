$address = [Net.Dns]::GetHostAddresses($env:GP_HOST) |
    Where-Object { $_.AddressFamily -eq 'InterNetwork' } | Select-Object -First 1
if (!$address) { throw 'Path MTU discovery requires an IPv4 address.' }
$route = Find-NetRoute -RemoteIPAddress $address.ToString() | Select-Object -First 1
$iface = Get-NetIPInterface -InterfaceIndex $route.InterfaceIndex -AddressFamily IPv4
if (!$iface) { throw 'The IPv4 interface could not be identified.' }
if ($env:GP_INTERFACE -and ($env:GP_INTERFACE -ne $iface.InterfaceAlias)) {
    throw "Windows routes this target through $($iface.InterfaceAlias). Verify the chosen interface."
}
$ceiling = [long]$iface.NlMtu
if ($ceiling -lt 68 -or $ceiling -gt 65528) { throw 'Unsupported interface MTU.' }
$ping = [Net.NetworkInformation.Ping]::new()
$options = [Net.NetworkInformation.PingOptions]::new(64, $true)
$probes = @()
$low = 67
$high = $ceiling
$size = $high
try {
    while ($low -lt $high) {
        # ICMP payload excludes the IPv4 and ICMP headers.
        $payload = [byte[]]::new($size - 28)
        $reply = $ping.Send($address, 1200, $payload, $options)
        if ($reply.Status -eq 'TimedOut') { $reply = $ping.Send($address, 1200, $payload, $options) }
        if ($reply.Status -eq 'Success') {
            $probes += @{size=$size; success=$true; latency_ms=$reply.RoundtripTime}
            $low = $size
        } elseif ($reply.Status -eq 'PacketTooBig') {
            $probes += @{size=$size; success=$false; latency_ms=$null}
            $high = $size - 1
        } else {
            throw "IPv4 echo returned $($reply.Status) at $size bytes. MTU is inconclusive."
        }
        $size = [int][Math]::Ceiling(($low + $high) / 2)
    }
    @{interface_name=$iface.InterfaceAlias; system_mtu=$ceiling; probes=$probes} |
        ConvertTo-Json -Depth 4 -Compress
} finally {
    $ping.Dispose()
}
