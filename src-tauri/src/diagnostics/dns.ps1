$null = Get-Command Resolve-DnsName
$results = @(foreach ($name in $env:GP_DOMAINS.Split(',')) {
    $params = @{Name=$name; Type='A'; DnsOnly=$true; NoHostsFile=$true; QuickTimeout=$true}
    if ($env:GP_SERVER) { $params.Server = $env:GP_SERVER }
    $answers = @()
    $failure = $null
    $timer = [Diagnostics.Stopwatch]::StartNew()
    try {
        $records = Resolve-DnsName @params
        $timer.Stop()
        $answers = @($records | Where-Object { $_.Type -eq 'A' -and $_.Section -eq 'Answer' } |
            Select-Object -ExpandProperty IPAddress -Unique)
    } catch {
        $timer.Stop()
        $failure = $_.Exception.Message
    }
    @{name=$name; answers=$answers; latency_ms=$timer.Elapsed.TotalMilliseconds; error=$failure}
})
ConvertTo-Json -InputObject $results -Depth 4 -Compress
