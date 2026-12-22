use std::fs;
use std::path::Path;

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use p12_keystore::{KeyStore, Pkcs12ImportPolicy};
use pkcs8::{EncryptedPrivateKeyInfoRef, LineEnding, SecretDocument};
use reqwest::{Certificate, Identity};

use crate::workspace::ClientCertificate;

const ENCRYPTED_KEY: &str = "ENCRYPTED PRIVATE KEY";
const LINE_WIDTH: usize = 64;

pub fn applies_to(certificate: &ClientCertificate, host: &str) -> bool {
    certificate.hosts.is_empty()
        || certificate.hosts.iter().any(|pattern| {
            let (pattern, host) = (pattern.to_lowercase(), host.to_lowercase());
            match pattern.strip_prefix("*.") {
                Some(domain) => host
                    .strip_suffix(domain)
                    .is_some_and(|prefix| prefix.ends_with('.')),
                None => pattern == host,
            }
        })
}

pub fn load(certificate: &ClientCertificate) -> Result<Identity, String> {
    let pem = bundle(certificate)?;
    Identity::from_pem(pem.as_bytes()).map_err(|error| format!("client certificate: {error}"))
}

pub fn load_ca(path: &str) -> Result<Vec<Certificate>, String> {
    let pem = read(path)?;
    let certificates =
        Certificate::from_pem_bundle(&pem).map_err(|error| format!("{path}: {error}"))?;
    if certificates.is_empty() {
        return Err(format!("{path}: no certificate found"));
    }
    Ok(certificates)
}

fn bundle(certificate: &ClientCertificate) -> Result<String, String> {
    let passphrase = certificate.passphrase.as_deref().unwrap_or_default();
    if let Some(path) = &certificate.pfx {
        return from_pkcs12(&read(path)?, passphrase).map_err(|error| format!("{path}: {error}"));
    }
    let Some(cert) = &certificate.cert else {
        return Err("client certificate: set cert and key, or pfx".to_string());
    };
    let mut pem = read_text(cert)?;
    if let Some(key) = &certificate.key {
        pem.push('\n');
        pem.push_str(&read_text(key)?);
    }
    if pem.contains(ENCRYPTED_KEY) {
        pem = decrypt_keys(&pem, passphrase)?;
    }
    Ok(pem)
}

fn read(path: &str) -> Result<Vec<u8>, String> {
    fs::read(Path::new(path)).map_err(|error| format!("{path}: {error}"))
}

fn read_text(path: &str) -> Result<String, String> {
    String::from_utf8(read(path)?).map_err(|_| format!("{path}: not a PEM file"))
}

fn decrypt_keys(pem: &str, passphrase: &str) -> Result<String, String> {
    let begin = format!("-----BEGIN {ENCRYPTED_KEY}-----");
    let end = format!("-----END {ENCRYPTED_KEY}-----");
    let start = pem.find(&begin).unwrap_or_default();
    let stop = pem
        .find(&end)
        .map(|index| index + end.len())
        .ok_or("the encrypted private key is truncated")?;
    let (_, document) = SecretDocument::from_pem(&pem[start..stop].replace("\r\n", "\n"))
        .map_err(|error| format!("private key: {error}"))?;
    let decrypted = EncryptedPrivateKeyInfoRef::try_from(document.as_bytes())
        .map_err(|error| format!("private key: {error}"))?
        .decrypt(passphrase)
        .map_err(|_| "could not decrypt the private key, check the passphrase".to_string())?;
    let key = decrypted
        .to_pem("PRIVATE KEY", LineEnding::LF)
        .map_err(|error| format!("private key: {error}"))?;
    Ok(format!("{}{}{}", &pem[..start], *key, &pem[stop..]))
}

fn from_pkcs12(data: &[u8], passphrase: &str) -> Result<String, String> {
    let store = KeyStore::from_pkcs12(data, passphrase, Pkcs12ImportPolicy::Relaxed)
        .map_err(|error| format!("could not open it, check the passphrase ({error})"))?;
    let (_, chain) = store
        .private_key_chain()
        .ok_or("it has no private key with a certificate")?;
    let mut pem = encode_pem("PRIVATE KEY", chain.key().as_der());
    for certificate in chain.certs() {
        pem.push_str(&encode_pem("CERTIFICATE", certificate.as_der()));
    }
    Ok(pem)
}

fn encode_pem(label: &str, der: &[u8]) -> String {
    let encoded = STANDARD.encode(der);
    let lines: Vec<&str> = encoded
        .as_bytes()
        .chunks(LINE_WIDTH)
        .filter_map(|chunk| std::str::from_utf8(chunk).ok())
        .collect();
    format!(
        "-----BEGIN {label}-----\n{}\n-----END {label}-----\n",
        lines.join("\n")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> Option<String> {
        Some(format!(
            "{}/src/http/testdata/{name}",
            env!("CARGO_MANIFEST_DIR")
        ))
    }

    fn certificate() -> ClientCertificate {
        ClientCertificate {
            cert: fixture("client.pem"),
            key: fixture("client.key"),
            ..ClientCertificate::default()
        }
    }

    #[test]
    fn loads_pem_encrypted_pem_and_pkcs12() {
        load(&certificate()).unwrap();
        let mut encrypted = certificate();
        encrypted.key = fixture("client.encrypted.key");
        encrypted.passphrase = Some("s3cret".into());
        load(&encrypted).unwrap();
        encrypted.passphrase = Some("wrong".into());
        assert!(load(&encrypted).unwrap_err().contains("passphrase"));
        let mut pfx = ClientCertificate {
            pfx: fixture("client.pfx"),
            passphrase: Some("s3cret".into()),
            ..ClientCertificate::default()
        };
        load(&pfx).unwrap();
        pfx.passphrase = Some("wrong".into());
        assert!(load(&pfx).unwrap_err().contains("passphrase"));
        assert_eq!(load_ca(&fixture("ca.pem").unwrap()).unwrap().len(), 1);
    }

    #[test]
    fn explains_missing_files() {
        let missing = ClientCertificate {
            cert: Some("nope.pem".into()),
            ..ClientCertificate::default()
        };
        assert!(load(&missing).unwrap_err().starts_with("nope.pem:"));
        assert!(load(&ClientCertificate::default()).is_err());
    }

    #[test]
    fn limits_a_certificate_to_its_hosts() {
        let mut limited = certificate();
        assert!(applies_to(&limited, "api.test"));
        limited.hosts = vec!["api.bank.test".into(), "*.internal.test".into()];
        assert!(applies_to(&limited, "API.bank.test"));
        assert!(applies_to(&limited, "a.internal.test"));
        assert!(!applies_to(&limited, "internal.test"));
        assert!(!applies_to(&limited, "evilinternal.test"));
        assert!(!applies_to(&limited, "other.test"));
    }
}
