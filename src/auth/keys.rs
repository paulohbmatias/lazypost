use rsa::pkcs1::DecodeRsaPrivateKey;
use rsa::pkcs8::DecodePrivateKey;
use rsa::signature::{RandomizedSigner, SignatureEncoding, Signer};
use rsa::RsaPrivateKey;
use sha1::Sha1;
use sha2::{Sha256, Sha384, Sha512};

use super::support::{base64_decode_lenient, HashKind};

pub(super) enum PrivateKey {
    Rsa(Box<RsaPrivateKey>),
    P256(p256::SecretKey),
    P384(p384::SecretKey),
    P521(p521::SecretKey),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Curve {
    P256,
    P384,
    P521,
}

pub(super) fn parse_private_key(text: &str) -> Result<PrivateKey, String> {
    let (label, der) = decode_pem(text)?;
    match label.as_str() {
        "PRIVATE KEY" => parse_pkcs8(&der),
        "RSA PRIVATE KEY" => RsaPrivateKey::from_pkcs1_der(&der)
            .map(|key| PrivateKey::Rsa(Box::new(key)))
            .map_err(|error| format!("invalid RSA private key: {error}")),
        "EC PRIVATE KEY" => parse_sec1(&der),
        "ENCRYPTED PRIVATE KEY" => Err("encrypted private keys are not supported".to_string()),
        other => Err(format!("unsupported PEM block '{other}'")),
    }
}

pub(super) fn parse_pkcs8(der: &[u8]) -> Result<PrivateKey, String> {
    if let Ok(key) = RsaPrivateKey::from_pkcs8_der(der) {
        return Ok(PrivateKey::Rsa(Box::new(key)));
    }
    if let Ok(key) = p256::SecretKey::from_pkcs8_der(der) {
        return Ok(PrivateKey::P256(key));
    }
    if let Ok(key) = p384::SecretKey::from_pkcs8_der(der) {
        return Ok(PrivateKey::P384(key));
    }
    if let Ok(key) = p521::SecretKey::from_pkcs8_der(der) {
        return Ok(PrivateKey::P521(key));
    }
    Err("unsupported PKCS#8 private key".to_string())
}

fn parse_sec1(der: &[u8]) -> Result<PrivateKey, String> {
    if let Ok(key) = p256::SecretKey::from_sec1_der(der) {
        return Ok(PrivateKey::P256(key));
    }
    if let Ok(key) = p384::SecretKey::from_sec1_der(der) {
        return Ok(PrivateKey::P384(key));
    }
    if let Ok(key) = p521::SecretKey::from_sec1_der(der) {
        return Ok(PrivateKey::P521(key));
    }
    Err("unsupported EC private key".to_string())
}

fn decode_pem(text: &str) -> Result<(String, Vec<u8>), String> {
    let normalized = text.replace("\\n", "\n");
    let begin = normalized
        .find("-----BEGIN ")
        .ok_or_else(|| "private key must be PEM encoded".to_string())?;
    let rest = &normalized[begin + "-----BEGIN ".len()..];
    let label_end = rest
        .find("-----")
        .ok_or_else(|| "malformed PEM header".to_string())?;
    let label = rest[..label_end].trim().to_string();
    let body = &rest[label_end + "-----".len()..];
    let body_end = body
        .find("-----END ")
        .ok_or_else(|| "malformed PEM footer".to_string())?;
    let encoded = &body[..body_end];
    if encoded.contains(':') {
        return Err("encrypted private keys are not supported".to_string());
    }
    let der = base64_decode_lenient(encoded)?;
    Ok((label, der))
}

pub(super) fn sign_rsa_pkcs1(
    key: &PrivateKey,
    hash: HashKind,
    message: &[u8],
) -> Result<Vec<u8>, String> {
    let PrivateKey::Rsa(key) = key else {
        return Err("an RSA private key is required".to_string());
    };
    let key = key.as_ref().clone();
    let signature = match hash {
        HashKind::Sha1 => rsa::pkcs1v15::SigningKey::<Sha1>::new(key)
            .try_sign(message)
            .map(|signature| signature.to_vec()),
        HashKind::Sha256 => rsa::pkcs1v15::SigningKey::<Sha256>::new(key)
            .try_sign(message)
            .map(|signature| signature.to_vec()),
        HashKind::Sha384 => rsa::pkcs1v15::SigningKey::<Sha384>::new(key)
            .try_sign(message)
            .map(|signature| signature.to_vec()),
        HashKind::Sha512 => rsa::pkcs1v15::SigningKey::<Sha512>::new(key)
            .try_sign(message)
            .map(|signature| signature.to_vec()),
    };
    signature.map_err(|error| format!("RSA signing failed: {error}"))
}

pub(super) fn sign_rsa_pss(
    key: &PrivateKey,
    hash: HashKind,
    message: &[u8],
) -> Result<Vec<u8>, String> {
    let PrivateKey::Rsa(key) = key else {
        return Err("an RSA private key is required".to_string());
    };
    let key = key.as_ref().clone();
    let mut rng = rand::rngs::OsRng;
    let signature = match hash {
        HashKind::Sha1 => rsa::pss::BlindedSigningKey::<Sha1>::new(key)
            .try_sign_with_rng(&mut rng, message)
            .map(|signature| signature.to_vec()),
        HashKind::Sha256 => rsa::pss::BlindedSigningKey::<Sha256>::new(key)
            .try_sign_with_rng(&mut rng, message)
            .map(|signature| signature.to_vec()),
        HashKind::Sha384 => rsa::pss::BlindedSigningKey::<Sha384>::new(key)
            .try_sign_with_rng(&mut rng, message)
            .map(|signature| signature.to_vec()),
        HashKind::Sha512 => rsa::pss::BlindedSigningKey::<Sha512>::new(key)
            .try_sign_with_rng(&mut rng, message)
            .map(|signature| signature.to_vec()),
    };
    signature.map_err(|error| format!("RSA-PSS signing failed: {error}"))
}

pub(super) fn sign_ecdsa(
    key: &PrivateKey,
    curve: Curve,
    message: &[u8],
) -> Result<Vec<u8>, String> {
    let failure = |error: p256::ecdsa::Error| format!("ECDSA signing failed: {error}");
    match (key, curve) {
        (PrivateKey::P256(secret), Curve::P256) => {
            let signer = p256::ecdsa::SigningKey::from(secret);
            let signature: p256::ecdsa::Signature = signer.try_sign(message).map_err(failure)?;
            Ok(signature.to_bytes().to_vec())
        }
        (PrivateKey::P384(secret), Curve::P384) => {
            let signer = p384::ecdsa::SigningKey::from(secret);
            let signature: p384::ecdsa::Signature = signer.try_sign(message).map_err(failure)?;
            Ok(signature.to_bytes().to_vec())
        }
        (PrivateKey::P521(secret), Curve::P521) => {
            let signer =
                p521::ecdsa::SigningKey::from_bytes(&secret.to_bytes()).map_err(failure)?;
            let signature: p521::ecdsa::Signature = signer.try_sign(message).map_err(failure)?;
            Ok(signature.to_bytes().to_vec())
        }
        (_, curve) => Err(format!("an EC private key on curve {curve:?} is required")),
    }
}
