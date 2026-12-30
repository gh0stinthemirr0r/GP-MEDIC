$observed = @{chain=@(); warnings=@(); policy_errors=1; tls_version=''; cipher_suite=''}
$validate = [Net.Security.RemoteCertificateValidationCallback]{
    param($sender, $cert, $chain, $errors)
    $observed.policy_errors = [int]$errors
    $observed.warnings = @($chain.ChainStatus | ForEach-Object { $_.StatusInformation.Trim() })
    $observed.chain = @(foreach ($item in $chain.ChainElements) {
        $c = $item.Certificate
        $san = @($c.Extensions | Where-Object { $_.Oid.Value -eq '2.5.29.17' } |
            ForEach-Object { $_.Format($true) -split '[\r\n]+' } |
            Where-Object { $_ } | ForEach-Object { ($_ -split '=',2)[-1].Trim() })
        $usage = @($c.Extensions | Where-Object { $_.Oid.Value -eq '2.5.29.15' } |
            ForEach-Object { $_.Format($false) })
        $now = [DateTime]::UtcNow
        @{
            subject=$c.Subject; issuer=$c.Issuer; serial=$c.SerialNumber
            not_before=$c.NotBefore.ToUniversalTime().ToString('o')
            not_after=$c.NotAfter.ToUniversalTime().ToString('o')
            days_until_expiry=[int][Math]::Floor(($c.NotAfter.ToUniversalTime() - $now).TotalDays)
            is_expired=($c.NotAfter.ToUniversalTime() -le $now)
            is_self_signed=($c.Subject -eq $c.Issuer)
            signature_algorithm=$c.SignatureAlgorithm.FriendlyName
            san_entries=$san; key_usage=$usage
        }
    })
    return ($errors -eq [Net.Security.SslPolicyErrors]::None)
}
$tcp = [Net.Sockets.TcpClient]::new()
try {
    $tcp.Connect($env:GP_HOST, [int]$env:GP_PORT)
    $ssl = [Net.Security.SslStream]::new($tcp.GetStream(), $false, $validate)
    try {
        $ssl.AuthenticateAsClient($env:GP_HOST, $null, [Security.Authentication.SslProtocols]::None, $false)
        $observed.tls_version = $ssl.SslProtocol.ToString()
        # .NET Framework exposes the bulk cipher and strength, not the full suite name.
        $observed.cipher_suite = "$($ssl.CipherAlgorithm) ($($ssl.CipherStrength) bit)"
    } catch {
        if (!$observed.chain.Count -or !$observed.policy_errors) { throw }
    }
    $observed | ConvertTo-Json -Depth 6 -Compress
} finally {
    if ($ssl) { $ssl.Dispose() }
    $tcp.Dispose()
}
