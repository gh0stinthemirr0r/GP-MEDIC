# Run after a complete x64 Tauri build, including both installers.
[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$config = Get-Content -LiteralPath (Join-Path $root 'src-tauri/tauri.conf.json') -Raw | ConvertFrom-Json
$version = $config.version
if ($version -notmatch '^\d+\.\d+\.\d+$') { throw 'Expected a stable version.' }
$stem = "GP-Medic_${version}_x64"
$stage = Join-Path $root "dist/$stem"
$zip = "$stage.zip"
if ((Test-Path -LiteralPath $stage) -or (Test-Path -LiteralPath $zip)) {
    throw "Release already staged. Archive the existing output before building again. $stage"
}
$release = Join-Path $root 'src-tauri/target/release'
$binary = Get-Item -LiteralPath (Join-Path $release 'GP-Medic.exe')
if ($binary.VersionInfo.ProductVersion -ne $version) { throw 'Executable version does not match the app.' }
$msi = Get-Item -LiteralPath (Join-Path $release "bundle/msi/${stem}_en-US.msi")
$setup = Get-Item -LiteralPath (Join-Path $release "bundle/nsis/${stem}-setup.exe")
# Tauri updates the EXE's bundle marker for each packaging format and restores
# it afterwards. Its timestamp can therefore be later than both installers.
$compiled = Get-Item -LiteralPath (Join-Path $release 'GP-Medic.d')
foreach ($installer in @($msi, $setup)) {
    if ($installer.LastWriteTimeUtc -lt $compiled.LastWriteTimeUtc) { throw "Rebuild $($installer.Name) before staging." }
}

# Keep collection explicit. Never include live logs, local databases or captures.
$support = @(
    'LICENSE', 'public/inter-license.txt', 'public/jetbrains-mono-license.txt',
    'src-tauri/assets/fonts/LICENSE.txt', 'docs/overview.png', 'docs/diagnostics.png',
    'docs/playbook.png', 'docs/VALIDATION.md',
    'docs/RELEASE-RESEARCH.md', 'tests/fixtures/PanGPA.txt', 'tests/fixtures/PanGPS.txt',
    'src/lib/intelligence/catalog.json', 'src/lib/intelligence/version.ts'
)
foreach ($path in $support) {
    $out = Join-Path $stage $path
    [void][IO.Directory]::CreateDirectory((Split-Path -Parent $out))
    Copy-Item -LiteralPath (Join-Path $root $path) -Destination $out
}
foreach ($file in @($binary, $msi, $setup)) { Copy-Item -LiteralPath $file.FullName -Destination $stage }
$readme = [IO.File]::ReadAllText((Join-Path $root 'README.md'))
$operator = $readme.Substring(0, $readme.IndexOf('## Build and test'))
$operator += "## Package files`n`nRun GP-Medic.exe on Windows x64 with WebView2, or choose one installer for an approved deployment. Review the validation plan before rollout. The two example text files contain synthetic events. Verify SHA256SUMS against a trusted copy before use.`n"
$utf8 = [Text.UTF8Encoding]::new($false)
[IO.File]::WriteAllText((Join-Path $stage 'README.md'), $operator, $utf8)
$manifest = Get-ChildItem -LiteralPath $stage -Recurse -File | Sort-Object FullName | ForEach-Object {
    $relative = $_.FullName.Substring($stage.Length + 1).Replace('\', '/')
    (Get-FileHash -Algorithm SHA256 -LiteralPath $_.FullName).Hash.ToLowerInvariant() + '  ' + $relative
}
[IO.File]::WriteAllLines((Join-Path $stage 'SHA256SUMS'), [string[]]$manifest, $utf8)
Add-Type -AssemblyName System.IO.Compression.FileSystem
[IO.Compression.ZipFile]::CreateFromDirectory($stage, $zip, [IO.Compression.CompressionLevel]::Optimal, $true)
Get-FileHash -Algorithm SHA256 -LiteralPath $zip
