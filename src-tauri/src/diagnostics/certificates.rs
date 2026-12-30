use super::probe;
use crate::models::diagnostic::*;
use chrono::Utc;
use serde::Deserialize;

#[derive(Deserialize)]
struct Handshake {
    chain: Vec<CertificateInfo>,
    policy_errors: u8,
    warnings: Vec<String>,
    tls_version: String,
    cipher_suite: String,
}

pub async fn validate_certificate(target: &str, port: u16) -> Result<CertValidationResult, String> {
    probe::check_host(target)?;
    if port == 0 {
        return Err("Use a TCP port from 1 to 65535.".into());
    }
    // One TLS handshake. No credentials, HTTP, redirects or trust exceptions.
    let observation = probe::powershell::<Handshake>(
        include_str!("certificates.ps1"),
        &[("GP_HOST", target), ("GP_PORT", &port.to_string())],
        15,
    )
    .await?;
    summarize(target, port, observation)
}

fn summarize(
    target: &str,
    port: u16,
    observation: Handshake,
) -> Result<CertValidationResult, String> {
    // SslPolicyErrors: 1 = absent, 2 = name mismatch, 4 = chain errors.
    // Windows checks DNS SANs, IP SANs and wildcard scope.
    if observation.chain.is_empty() || observation.policy_errors & 1 != 0 {
        return Err("The endpoint did not present a certificate chain.".into());
    }
    let hostname_match = observation.policy_errors & 2 == 0;
    let chain_valid =
        observation.policy_errors & 4 == 0 && !observation.chain.iter().any(|cert| cert.is_expired);
    let mut warnings = observation.warnings;
    if !hostname_match {
        warnings.push("The certificate name does not match the requested host.".into());
    }
    if !chain_valid && warnings.is_empty() {
        warnings.push("Windows could not validate the certificate chain.".into());
    }
    for cert in &observation.chain {
        if cert.is_expired {
            warnings.push(format!("Expired certificate · {}", cert.subject));
        } else if cert.days_until_expiry < 30 {
            warnings.push(format!(
                "{} expires in {} days.",
                cert.subject, cert.days_until_expiry
            ));
        }
    }
    let status = if !chain_valid || !hostname_match || observation.policy_errors != 0 {
        DiagnosticStatus::Fail
    } else if !warnings.is_empty() {
        DiagnosticStatus::Warning
    } else {
        DiagnosticStatus::Pass
    };
    Ok(CertValidationResult {
        target: target.to_string(),
        port,
        chain: observation.chain,
        chain_valid,
        hostname_match,
        revocation_checked: false,
        revocation_status: None,
        tls_version: observation.tls_version,
        cipher_suite: observation.cipher_suite,
        status,
        warnings,
        timestamp: Utc::now(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn result(flags: u8, days: i64) -> CertValidationResult {
        let leaf = CertificateInfo {
            subject: "CN=vpn.test".into(),
            issuer: String::new(),
            serial: String::new(),
            not_before: String::new(),
            not_after: String::new(),
            days_until_expiry: days,
            san_entries: vec![],
            is_expired: days < 0,
            is_self_signed: false,
            signature_algorithm: String::new(),
            key_usage: vec![],
        };
        summarize(
            "vpn.test",
            443,
            Handshake {
                chain: vec![leaf],
                policy_errors: flags,
                warnings: vec![],
                tls_version: String::new(),
                cipher_suite: String::new(),
            },
        )
        .unwrap()
    }

    #[test]
    fn uses_os_name_validation_independently_of_chain_validation() {
        let mismatch = result(2, 90);
        assert!(!mismatch.hostname_match);
        assert!(mismatch.chain_valid);
        assert_eq!(mismatch.status, DiagnosticStatus::Fail);
        assert!(!result(4, 90).chain_valid);
        assert!(result(4, 90).hostname_match);
        assert_eq!(result(0, 2).status, DiagnosticStatus::Warning);
        assert_eq!(result(0, 80).status, DiagnosticStatus::Pass);
        assert_eq!(result(0, -1).status, DiagnosticStatus::Fail);
    }
}
