$address = [Net.Dns]::GetHostAddresses($env:GP_HOST) | Select-Object -First 1
if (!$address) { throw 'DNS returned no address for this host.' }
$payload = [byte[]]::new([int]$env:GP_SIZE)
$count = [int]$env:GP_COUNT
$ping = [Net.NetworkInformation.Ping]::new()
$sent = 0
$timer = [Diagnostics.Stopwatch]::StartNew()
try {
    $samples = @(for ($i = 0; $i -lt $count; $i++) {
        if ($timer.Elapsed.TotalSeconds -ge 30) { break }
        $reply = $ping.Send($address, [int]$env:GP_TIMEOUT, $payload)
        $sent++
        if ($reply.Status -eq 'Success') { $reply.RoundtripTime }
        if ($sent -lt $count) { Start-Sleep -Milliseconds ([int]$env:GP_INTERVAL) }
    })
    @{sent=$sent; samples=$samples} | ConvertTo-Json -Compress
} finally {
    $ping.Dispose()
}
