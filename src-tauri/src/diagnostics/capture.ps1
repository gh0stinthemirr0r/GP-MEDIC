$ErrorActionPreference = 'Stop'
$netsh = "$env:SystemRoot\System32\netsh.exe"
$session = "sessionname=$env:GP_SESSION"
$stopFile = [IO.Path]::ChangeExtension($env:GP_ETL, 'stop')
$parent = [Diagnostics.Process]::GetProcessById([int]$env:GP_PARENT)
$params = @(
    'trace', 'start', $session, "scenario=$env:GP_SCENARIO", "traceFile=$env:GP_ETL",
    "maxSize=$env:GP_MB", 'fileMode=single', 'report=disabled', 'persistent=no',
    'overwrite=no', 'capture=yes', 'PacketTruncateBytes=256'
)
if ($env:GP_INTERFACE) { $params += "CaptureInterface=$env:GP_INTERFACE" }
$started = $false
try {
    & $netsh @params | Out-Null
    if ($LASTEXITCODE -ne 0) { throw 'Capture could not start.' }
    $started = $true
    $timer = [Diagnostics.Stopwatch]::StartNew()
    [Console]::WriteLine('STARTED')
    while ($timer.Elapsed.TotalSeconds -lt [int]$env:GP_DURATION -and !$parent.HasExited -and ![IO.File]::Exists($stopFile)) {
        Start-Sleep -Milliseconds 250
    }
} finally {
    if ([IO.File]::Exists($stopFile)) { [IO.File]::Delete($stopFile) }
    if ($started) {
        & $netsh trace stop $session | Out-Null
        if ($LASTEXITCODE -ne 0) { throw 'Trace did not stop.' }
    }
}
