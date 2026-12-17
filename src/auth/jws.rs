use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use serde_json::{Map, Value};

use super::keys::{sign_ecdsa, sign_rsa_pkcs1, sign_rsa_pss, Curve, PrivateKey};
use super::support::{hmac, HashKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Algorithm {
    Hmac(HashKind),
    Rsa(HashKind),
    Pss(HashKind),
    Ecdsa(Curve),
}

pub(super) enum Key {
    Secret(Vec<u8>),
    Private(PrivateKey),
}

impl Algorithm {
    pub fn parse(name: &str) -> Option<Self> {
        let algorithm = match name {
            "HS256" => Self::Hmac(HashKind::Sha256),
            "HS384" => Self::Hmac(HashKind::Sha384),
            "HS512" => Self::Hmac(HashKind::Sha512),
            "RS256" => Self::Rsa(HashKind::Sha256),
            "RS384" => Self::Rsa(HashKind::Sha384),
            "RS512" => Self::Rsa(HashKind::Sha512),
            "PS256" => Self::Pss(HashKind::Sha256),
            "PS384" => Self::Pss(HashKind::Sha384),
            "PS512" => Self::Pss(HashKind::Sha512),
            "ES256" => Self::Ecdsa(Curve::P256),
            "ES384" => Self::Ecdsa(Curve::P384),
            "ES512" => Self::Ecdsa(Curve::P521),
            _ => return None,
        };
        Some(algorithm)
    }

    pub fn is_hmac(self) -> bool {
        matches!(self, Self::Hmac(_))
    }
}

pub(super) fn encode(
    algorithm: Algorithm,
    key: &Key,
    header: &Map<String, Value>,
    payload: &Value,
) -> Result<String, String> {
    let header = serde_json::to_vec(header).map_err(|error| error.to_string())?;
    let payload = serde_json::to_vec(payload).map_err(|error| error.to_string())?;
    let input = format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(header),
        URL_SAFE_NO_PAD.encode(payload)
    );
    let signature = sign(algorithm, key, input.as_bytes())?;
    Ok(format!("{input}.{}", URL_SAFE_NO_PAD.encode(signature)))
}

fn sign(algorithm: Algorithm, key: &Key, input: &[u8]) -> Result<Vec<u8>, String> {
    match (algorithm, key) {
        (Algorithm::Hmac(hash), Key::Secret(secret)) => Ok(hmac(hash, secret, input)),
        (Algorithm::Rsa(hash), Key::Private(key)) => sign_rsa_pkcs1(key, hash, input),
        (Algorithm::Pss(hash), Key::Private(key)) => sign_rsa_pss(key, hash, input),
        (Algorithm::Ecdsa(curve), Key::Private(key)) => sign_ecdsa(key, curve, input),
        _ => Err("the key does not match the algorithm".to_string()),
    }
}
