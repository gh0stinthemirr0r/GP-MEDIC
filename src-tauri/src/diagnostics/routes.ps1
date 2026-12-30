$drivers = @{}
$metrics = @{}
$addresses = @{}
Get-NetAdapter -IncludeHidden | ForEach-Object {
    $drivers[[int]$_.ifIndex] = $_.InterfaceDescription
}
Get-NetIPInterface -AddressFamily IPv4 | ForEach-Object {
    $metrics[[int]$_.InterfaceIndex] = $_.InterfaceMetric
}
Get-NetIPAddress -AddressFamily IPv4 | Where-Object {
    $_.AddressState -eq 'Preferred' -and !$_.SkipAsSource
} | ForEach-Object { $addresses[[int]$_.InterfaceIndex] = $_.IPAddress }
$routes = @(Get-NetRoute -AddressFamily IPv4 -PolicyStore ActiveStore | ForEach-Object {
    $idx = [int]$_.InterfaceIndex
    if (!$metrics.ContainsKey($idx)) { throw 'Route table changed during capture. Retry the snapshot.' }
    @{
        prefix=$_.DestinationPrefix; next_hop=$_.NextHop
        address=[string]$addresses[$idx]; interface=$_.InterfaceAlias
        description=[string]$drivers[$idx]
        route_metric=[long]$_.RouteMetric; interface_metric=[long]$metrics[$idx]
    }
})
ConvertTo-Json -InputObject $routes -Depth 3 -Compress
