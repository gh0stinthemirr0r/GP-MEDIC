$doc = [System.Xml.XmlDocument]::new()
$doc.XmlResolver = $null
$doc.Load($env:GP_WFP)
$items = $doc.SelectNodes('/wfpdiag/filters/item')
if (!$items.Count) { throw 'No readable WFP filters were exported. Verify administrator access.' }
$gp = [Collections.Generic.List[object]]::new()
$blocking = [Collections.Generic.List[object]]::new()
foreach ($item in $items) {
    $name = [string]$item.displayData.name
    $isGP = $name -match 'Palo Alto Networks|GlobalProtect|PanGP'
    $block = $item.action.type -eq 'FWP_ACTION_BLOCK'
    if (!$isGP -and !$block) { continue }
    $record = @{
        filter_id=[string]$item.filterId; filter_name=$name
        provider=[string]$item.providerKey; layer=[string]$item.layerKey
        action=[string]$item.action.type; weight=[string]$item.effectiveWeight.uint64
        conditions=@($item.filterCondition.item | ForEach-Object { if ($_.fieldKey) { [string]$_.fieldKey } })
        is_gp_filter=$isGP
    }
    if ($isGP) { $gp.Add($record) }
    if ($block) { $blocking.Add($record) }
}
$warnings = @()
if (!$gp.Count) { $warnings += 'No display names matched GlobalProtect. Verify the installed filter driver separately.' }
if ($blocking.Count) { $warnings += 'Block filters are normal. Correlate their conditions and layers with the failed connection.' }
@{total_filters=$items.Count; gp_filters=$gp.ToArray(); blocking_filters=$blocking.ToArray(); warnings=$warnings; timestamp=''} |
    ConvertTo-Json -Depth 5 -Compress
