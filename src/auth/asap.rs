use chrono::{DateTime, Utc};
use serde_json::{Map, Value};

use super::jws::{encode, Algorithm, Key};
use super::keys::{parse_pkcs8, parse_private_key, PrivateKey};
use super::support::{base64_decode_lenient, has_authorization, percent_decode, value, value_or};
use super::{Params, Signable};

const DEFAULT_EXPIRY: i64 = 3600;

pub(super) fn sign(
    params: &Params,
    request: &mut Signable,
    now: DateTime<Utc>,
) -> Result<(), String> {
    if has_authorization(request.headers) {
        return Ok(());
    }
    let token = token(params, now, &uuid::Uuid::new_v4().to_string())?;
    request
        .headers
        .push(("Authorization".to_string(), format!("Bearer {token}")));
    Ok(())
}

fn token(params: &Params, now: DateTime<Utc>, fallback_jti: &str) -> Result<String, String> {
    let mut claims = match params.get("claims").map(|text| text.trim()) {
        Some(text) if !text.is_empty() => match serde_json::from_str::<Value>(text) {
            Ok(Value::Object(map)) => map,
            _ => return Err("Failed to parse claims".to_string()),
        },
        _ => Map::new(),
    };
    let issuer = claim_or_param(&claims, params, "iss");
    let subject = claim_or_param(&claims, params, "sub").or_else(|| issuer.clone());
    let audience = claim_or_param(&claims, params, "aud");
    let jti = truthy(claims.get("jti")).unwrap_or_else(|| Value::String(fallback_jti.to_string()));
    let timestamp = now.timestamp();
    let issued_at = truthy(claims.get("iat")).unwrap_or_else(|| Value::from(timestamp));
    let expiry = value(params, "exp")
        .and_then(leading_integer)
        .filter(|seconds| *seconds != 0)
        .unwrap_or(DEFAULT_EXPIRY);
    let expires_at = claims
        .get("exp")
        .and_then(|exp| match exp {
            Value::Number(number) => number.as_f64().map(|value| value.trunc() as i64),
            Value::String(text) => leading_integer(text),
            _ => None,
        })
        .filter(|seconds| *seconds != 0)
        .unwrap_or(timestamp + expiry);
    let kid = claim_or_param(&claims, params, "kid");
    let algorithm_name = value_or(params, "alg", "RS256");
    let private_key = value(params, "privateKey");

    let (Some(kid), Some(issuer), Some(audience), Some(private_key)) =
        (kid, issuer.clone(), audience, private_key)
    else {
        return Err("One or more of required claims missing".to_string());
    };
    let algorithm = Algorithm::parse(algorithm_name)
        .filter(|algorithm| !algorithm.is_hmac())
        .ok_or_else(|| "invalid algorithm".to_string())?;
    let kid_text = match &kid {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    };
    let key =
        load_key(&kid_text, private_key).map_err(|_| "Failed to parse private key.".to_string())?;

    claims.insert("iat".to_string(), issued_at);
    claims.insert("iss".to_string(), issuer);
    if let Some(subject) = subject {
        claims.insert("sub".to_string(), subject);
    }
    claims.insert("jti".to_string(), jti);
    claims.insert("aud".to_string(), audience);
    claims.insert("exp".to_string(), Value::from(expires_at));

    let mut header = Map::new();
    header.insert("alg".to_string(), Value::String(algorithm_name.to_string()));
    header.insert("kid".to_string(), kid);
    encode(
        algorithm,
        &Key::Private(key),
        &header,
        &Value::Object(claims),
    )
    .map_err(|_| "Failed to sign request with key.".to_string())
}

fn claim_or_param(claims: &Map<String, Value>, params: &Params, key: &str) -> Option<Value> {
    truthy(claims.get(key))
        .or_else(|| value(params, key).map(|text| Value::String(text.to_string())))
}

fn truthy(value: Option<&Value>) -> Option<Value> {
    value
        .filter(|value| match value {
            Value::Null => false,
            Value::Bool(flag) => *flag,
            Value::Number(number) => number.as_f64().is_some_and(|number| number != 0.0),
            Value::String(text) => !text.is_empty(),
            _ => true,
        })
        .cloned()
}

fn leading_integer(text: &str) -> Option<i64> {
    let trimmed = text.trim_start();
    let (sign, digits) = match trimmed.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, trimmed.strip_prefix('+').unwrap_or(trimmed)),
    };
    let end = digits
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(digits.len());
    digits[..end]
        .parse::<i64>()
        .ok()
        .map(|number| sign * number)
}

fn load_key(kid: &str, private_key: &str) -> Result<PrivateKey, String> {
    let without_newlines = private_key.replace('\n', "");
    let unquoted = without_newlines
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .unwrap_or(&without_newlines);
    let decoded = percent_decode(unquoted);
    let Some(uri) = decoded.strip_prefix("data:") else {
        return parse_private_key(&decoded);
    };
    let (meta, data) = uri
        .strip_prefix("application/pkcs8;kid=")
        .and_then(|rest| rest.split_once(";base64,"))
        .ok_or_else(|| "Malformed Data URI".to_string())?;
    if meta != kid {
        return Err("Supplied key id does not match the one included in data uri.".to_string());
    }
    parse_pkcs8(&base64_decode_lenient(data)?)
}

#[cfg(test)]
mod tests {
    use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
    use base64::Engine;
    use rsa::pkcs8::{DecodePrivateKey, EncodePrivateKey};
    use rsa::signature::Verifier;
    use serde_json::Value;

    use super::super::testing::{instant, params, Fixture, EC256_KEY, RSA_KEY};
    use super::token;

    fn decode(token: &str) -> (Value, Value, String, Vec<u8>) {
        let parts: Vec<&str> = token.split('.').collect();
        let header = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[0]).unwrap()).unwrap();
        let payload = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[1]).unwrap()).unwrap();
        let input = format!("{}.{}", parts[0], parts[1]);
        (
            header,
            payload,
            input,
            URL_SAFE_NO_PAD.decode(parts[2]).unwrap(),
        )
    }

    #[test]
    fn builds_postman_claims_and_verifies() {
        let now = instant("20240102T030405Z");
        let token = token(
            &params(&[
                ("kid", "service/key1"),
                ("iss", "service"),
                ("aud", "other"),
                ("privateKey", RSA_KEY),
                ("claims", r#"{"custom":true}"#),
            ]),
            now,
            "fixed-jti",
        )
        .unwrap();
        let (header, payload, input, signature) = decode(&token);
        assert_eq!(
            header.to_string(),
            r#"{"alg":"RS256","kid":"service/key1"}"#
        );
        assert_eq!(
            payload.to_string(),
            format!(
                r#"{{"custom":true,"iat":{t},"iss":"service","sub":"service","jti":"fixed-jti","aud":"other","exp":{e}}}"#,
                t = now.timestamp(),
                e = now.timestamp() + 3600
            )
        );
        let public = rsa::RsaPrivateKey::from_pkcs8_pem(RSA_KEY)
            .unwrap()
            .to_public_key();
        rsa::pkcs1v15::VerifyingKey::<sha2::Sha256>::new(public)
            .verify(
                input.as_bytes(),
                &rsa::pkcs1v15::Signature::try_from(signature.as_slice()).unwrap(),
            )
            .unwrap();
    }

    #[test]
    fn claims_take_priority_and_expiry_is_configurable() {
        let now = instant("20240102T030405Z");
        let token = token(
            &params(&[
                ("alg", "ES256"),
                ("kid", "k"),
                ("iss", "param-iss"),
                ("aud", "param-aud"),
                ("sub", "param-sub"),
                ("exp", "60"),
                ("privateKey", EC256_KEY),
                ("claims", r#"{"iss":"claim-iss","aud":["a","b"],"jti":"j"}"#),
            ]),
            now,
            "unused",
        )
        .unwrap();
        let (_, payload, _, signature) = decode(&token);
        assert_eq!(payload["iss"], "claim-iss");
        assert_eq!(payload["sub"], "param-sub");
        assert_eq!(payload["aud"], serde_json::json!(["a", "b"]));
        assert_eq!(payload["jti"], "j");
        assert_eq!(payload["exp"], now.timestamp() + 60);
        assert_eq!(signature.len(), 64);
    }

    #[test]
    fn accepts_data_uri_keys() {
        let der = rsa::RsaPrivateKey::from_pkcs8_pem(RSA_KEY)
            .unwrap()
            .to_pkcs8_der()
            .unwrap();
        let uri = format!(
            "data:application/pkcs8;kid=svc%2Fk;base64,{}",
            STANDARD.encode(der.as_bytes())
        );
        let base = [("iss", "s"), ("aud", "a"), ("privateKey", uri.as_str())];
        let mut matching = base.to_vec();
        matching.push(("kid", "svc/k"));
        assert!(token(&params(&matching), instant("20240102T030405Z"), "j").is_ok());
        let mut other = base.to_vec();
        other.push(("kid", "x"));
        assert_eq!(
            token(&params(&other), instant("20240102T030405Z"), "j"),
            Err("Failed to parse private key.".to_string())
        );
    }

    #[test]
    fn sign_adds_bearer_header_and_validates() {
        let mut fixture = Fixture::new("GET", "https://api.test/");
        fixture
            .sign(
                "asap",
                &params(&[
                    ("kid", "k"),
                    ("iss", "s"),
                    ("aud", "a"),
                    ("privateKey", RSA_KEY),
                ]),
            )
            .unwrap();
        assert!(fixture
            .header("Authorization")
            .unwrap()
            .starts_with("Bearer ey"));
        let mut fixture = Fixture::new("GET", "https://api.test/");
        assert_eq!(
            fixture.sign(
                "asap",
                &params(&[("kid", "k"), ("iss", "s"), ("privateKey", RSA_KEY)])
            ),
            Err("One or more of required claims missing".to_string())
        );
        assert_eq!(
            fixture.sign(
                "asap",
                &params(&[
                    ("kid", "k"),
                    ("iss", "s"),
                    ("aud", "a"),
                    ("alg", "HS256"),
                    ("privateKey", RSA_KEY)
                ])
            ),
            Err("invalid algorithm".to_string())
        );
    }
}
