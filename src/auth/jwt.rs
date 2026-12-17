use serde_json::{Map, Value};

use super::jws::{encode, Algorithm, Key};
use super::keys::parse_private_key;
use super::support::{
    base64_decode_lenient, flag, has_authorization, replace_query_param, value, value_or,
};
use super::{Params, Signable};

pub(super) fn sign(params: &Params, request: &mut Signable) -> Result<(), String> {
    let add_to = value_or(params, "addTokenTo", "header");
    if add_to == "header" && has_authorization(request.headers) {
        return Ok(());
    }
    let token = token(params)?;
    match add_to {
        "header" => {
            let prefix = params.get("headerPrefix").map_or("Bearer", String::as_str);
            let value = if prefix.is_empty() {
                token
            } else {
                format!("{prefix} {token}")
            };
            request.headers.push(("Authorization".to_string(), value));
        }
        "queryParam" => {
            let key = value_or(params, "queryParamKey", "token");
            replace_query_param(request.url, key, &token);
        }
        _ => {}
    }
    Ok(())
}

fn token(params: &Params) -> Result<String, String> {
    let name = value_or(params, "algorithm", "HS256");
    let algorithm = Algorithm::parse(name).ok_or_else(|| "invalid algorithm".to_string())?;
    let key = if algorithm.is_hmac() {
        let secret = value(params, "secret")
            .ok_or_else(|| "Invalid secret key. Enter a valid key.".to_string())?;
        if flag(params, "isSecretBase64Encoded", false) {
            Key::Secret(base64_decode_lenient(secret)?)
        } else {
            Key::Secret(secret.as_bytes().to_vec())
        }
    } else {
        let private_key = value(params, "privateKey")
            .ok_or_else(|| "Invalid private key. Enter a valid key.".to_string())?;
        Key::Private(parse_private_key(private_key)?)
    };
    let mut header = match parse_json(params, "header")? {
        Some(Value::Object(map)) => map,
        Some(Value::Null) | None => Map::new(),
        Some(_) => return Err("JWT header must be a JSON object".to_string()),
    };
    header.insert("alg".to_string(), Value::String(name.to_string()));
    let payload = match parse_json(params, "payload")? {
        Some(Value::Object(map)) => Value::Object(map),
        None => Value::Object(Map::new()),
        Some(_) => return Err("JWT payload must be a JSON object".to_string()),
    };
    encode(algorithm, &key, &header, &payload)
}

fn parse_json(params: &Params, key: &str) -> Result<Option<Value>, String> {
    match params.get(key).map(|text| text.trim()) {
        Some(text) if !text.is_empty() => serde_json::from_str(text)
            .map(Some)
            .map_err(|error| format!("invalid JWT {key} JSON: {error}")),
        _ => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use base64::Engine;
    use rsa::pkcs8::DecodePrivateKey;
    use rsa::signature::Verifier;

    use super::super::testing::{
        params, Fixture, EC256_KEY, EC384_KEY, EC521_KEY, RSA_KEY, RSA_PKCS1_KEY,
    };

    const JWT_IO: &str = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IkpvaG4gRG9lIiwiaWF0IjoxNTE2MjM5MDIyfQ.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c";

    fn split(token: &str) -> (String, String, Vec<u8>) {
        let parts: Vec<&str> = token.split('.').collect();
        assert_eq!(parts.len(), 3);
        let header = String::from_utf8(URL_SAFE_NO_PAD.decode(parts[0]).unwrap()).unwrap();
        let payload = String::from_utf8(URL_SAFE_NO_PAD.decode(parts[1]).unwrap()).unwrap();
        (header, payload, URL_SAFE_NO_PAD.decode(parts[2]).unwrap())
    }

    fn bearer(fixture: &Fixture) -> String {
        fixture
            .header("Authorization")
            .unwrap()
            .strip_prefix("Bearer ")
            .unwrap()
            .to_string()
    }

    #[test]
    fn matches_jwt_io_hs256_example() {
        let mut fixture = Fixture::new("GET", "https://api.test/");
        fixture
            .sign(
                "jwt",
                &params(&[
                    ("algorithm", "HS256"),
                    ("secret", "your-256-bit-secret"),
                    ("header", r#"{"alg":"HS256","typ":"JWT"}"#),
                    (
                        "payload",
                        r#"{"sub":"1234567890","name":"John Doe","iat":1516239022}"#,
                    ),
                ]),
            )
            .unwrap();
        assert_eq!(
            fixture.header("Authorization"),
            Some(format!("Bearer {JWT_IO}").as_str())
        );
    }

    #[test]
    fn base64_secret_and_query_param() {
        let mut fixture = Fixture::new("GET", "https://api.test/?token=old&x=1");
        fixture
            .sign(
                "jwt",
                &params(&[
                    ("algorithm", "HS256"),
                    ("secret", "eW91ci0yNTYtYml0LXNlY3JldA=="),
                    ("isSecretBase64Encoded", "true"),
                    ("header", r#"{"alg":"HS256","typ":"JWT"}"#),
                    (
                        "payload",
                        r#"{"sub":"1234567890","name":"John Doe","iat":1516239022}"#,
                    ),
                    ("addTokenTo", "queryParam"),
                ]),
            )
            .unwrap();
        assert_eq!(
            fixture.url.query(),
            Some(format!("x=1&token={JWT_IO}").as_str())
        );
    }

    #[test]
    fn default_header_carries_only_alg_and_extra_fields_keep_order() {
        let mut fixture = Fixture::new("GET", "https://api.test/");
        fixture
            .sign(
                "jwt",
                &params(&[
                    ("algorithm", "HS512"),
                    ("secret", "s"),
                    ("headerPrefix", "JWT"),
                ]),
            )
            .unwrap();
        let value = fixture.header("Authorization").unwrap().to_string();
        let (header, payload, signature) = split(value.strip_prefix("JWT ").unwrap());
        assert_eq!(header, r#"{"alg":"HS512"}"#);
        assert_eq!(payload, "{}");
        assert_eq!(signature.len(), 64);

        let mut fixture = Fixture::new("GET", "https://api.test/");
        fixture
            .sign(
                "jwt",
                &params(&[
                    ("algorithm", "HS384"),
                    ("secret", "s"),
                    ("header", r#"{"kid":"k1","alg":"none"}"#),
                ]),
            )
            .unwrap();
        let (header, _, _) = split(&bearer(&fixture));
        assert_eq!(header, r#"{"kid":"k1","alg":"HS384"}"#);
    }

    #[test]
    fn rsa_and_pss_signatures_verify() {
        let key = rsa::RsaPrivateKey::from_pkcs8_pem(RSA_KEY).unwrap();
        let public = key.to_public_key();
        for (algorithm, pem) in [
            ("RS256", RSA_KEY),
            ("RS512", RSA_PKCS1_KEY),
            ("PS384", RSA_KEY),
        ] {
            let mut fixture = Fixture::new("GET", "https://api.test/");
            fixture
                .sign(
                    "jwt",
                    &params(&[
                        ("algorithm", algorithm),
                        ("privateKey", pem),
                        ("payload", r#"{"a":1}"#),
                    ]),
                )
                .unwrap();
            let token = bearer(&fixture);
            let input = token.rsplit_once('.').unwrap().0.to_string();
            let (_, payload, signature) = split(&token);
            assert_eq!(payload, r#"{"a":1}"#);
            match algorithm {
                "RS256" => rsa::pkcs1v15::VerifyingKey::<sha2::Sha256>::new(public.clone())
                    .verify(
                        input.as_bytes(),
                        &rsa::pkcs1v15::Signature::try_from(signature.as_slice()).unwrap(),
                    )
                    .unwrap(),
                "RS512" => rsa::pkcs1v15::VerifyingKey::<sha2::Sha512>::new(public.clone())
                    .verify(
                        input.as_bytes(),
                        &rsa::pkcs1v15::Signature::try_from(signature.as_slice()).unwrap(),
                    )
                    .unwrap(),
                _ => rsa::pss::VerifyingKey::<sha2::Sha384>::new(public.clone())
                    .verify(
                        input.as_bytes(),
                        &rsa::pss::Signature::try_from(signature.as_slice()).unwrap(),
                    )
                    .unwrap(),
            }
        }
    }

    #[test]
    fn ecdsa_signatures_verify() {
        for (algorithm, pem, length) in [
            ("ES256", EC256_KEY, 64),
            ("ES384", EC384_KEY, 96),
            ("ES512", EC521_KEY, 132),
        ] {
            let mut fixture = Fixture::new("GET", "https://api.test/");
            fixture
                .sign(
                    "jwt",
                    &params(&[("algorithm", algorithm), ("privateKey", pem)]),
                )
                .unwrap();
            let token = bearer(&fixture);
            let input = token.rsplit_once('.').unwrap().0.to_string();
            let (_, _, signature) = split(&token);
            assert_eq!(signature.len(), length);
            if algorithm == "ES256" {
                use p256::pkcs8::DecodePrivateKey;
                let secret = p256::SecretKey::from_pkcs8_pem(pem).unwrap();
                let verifier =
                    p256::ecdsa::VerifyingKey::from(&p256::ecdsa::SigningKey::from(&secret));
                let signature = p256::ecdsa::Signature::from_slice(&signature).unwrap();
                verifier.verify(input.as_bytes(), &signature).unwrap();
            }
        }
    }

    #[test]
    fn reports_postman_errors() {
        let mut fixture = Fixture::new("GET", "https://api.test/");
        assert_eq!(
            fixture.sign("jwt", &params(&[("algorithm", "XS1"), ("secret", "s")])),
            Err("invalid algorithm".to_string())
        );
        assert_eq!(
            fixture.sign("jwt", &params(&[("algorithm", "HS256")])),
            Err("Invalid secret key. Enter a valid key.".to_string())
        );
        assert_eq!(
            fixture.sign("jwt", &params(&[("algorithm", "RS256"), ("secret", "s")])),
            Err("Invalid private key. Enter a valid key.".to_string())
        );
    }
}
