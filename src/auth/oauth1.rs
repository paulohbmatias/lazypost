use chrono::{DateTime, Utc};

use super::keys::{parse_private_key, sign_rsa_pkcs1};
use super::support::{
    base64_encode, digest, flag, form_decode, has_authorization, hmac, host_with_port,
    is_form_urlencoded, is_multipart, parse_form, percent_encode, random_from, raw_query_pairs,
    set_query, HashKind,
};
use super::{Params, Signable};

const NONCE_CHARS: &str = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXTZabcdefghiklmnopqrstuvwxyz";
const OAUTH_PARAMS: [&str; 10] = [
    "oauth_consumer_key",
    "oauth_token",
    "oauth_signature_method",
    "oauth_timestamp",
    "oauth_nonce",
    "oauth_version",
    "oauth_signature",
    "oauth_callback",
    "oauth_verifier",
    "oauth_body_hash",
];

enum Method {
    Hmac(HashKind),
    Rsa(HashKind),
    Plaintext,
}

pub(super) fn sign(
    params: &Params,
    request: &mut Signable,
    now: DateTime<Utc>,
) -> Result<(), String> {
    let keep_empty = flag(params, "addEmptyParamsToSign", false);
    let get = |key: &str| -> Option<String> {
        params
            .get(key)
            .filter(|value| keep_empty || !value.trim().is_empty())
            .cloned()
    };
    let present = |key: &str| get(key).filter(|value| !value.is_empty());

    let signature_method = params
        .get("signatureMethod")
        .filter(|value| !value.is_empty())
        .map_or("HMAC-SHA1", String::as_str);
    let method = parse_method(signature_method)?;
    let rsa = matches!(method, Method::Rsa(_));
    let consumer_key = present("consumerKey");
    if consumer_key.is_none()
        || (!rsa && present("consumerSecret").is_none())
        || (rsa && present("privateKey").is_none())
    {
        return Ok(());
    }
    let to_header = flag(params, "addParamsToHeader", true);
    if to_header && has_authorization(request.headers) {
        return Ok(());
    }

    let kept: Vec<(String, String)> = raw_query_pairs(request.url)
        .into_iter()
        .filter(|(key, _)| !OAUTH_PARAMS.contains(&form_decode(key).as_str()))
        .collect();
    set_query(request.url, &kept);

    let urlencoded = is_form_urlencoded(request.headers);
    let body_params = match (urlencoded, request.body) {
        (true, Some(body)) => parse_form(&String::from_utf8_lossy(body)),
        _ => Vec::new(),
    };
    let body_hash = match (
        &method,
        flag(params, "includeBodyHash", false) && !urlencoded,
    ) {
        (Method::Hmac(hash) | Method::Rsa(hash), true) => match request.body {
            Some(body) => Some(base64_encode(&digest(*hash, body))),
            None if is_multipart(request.headers) => None,
            None => Some(base64_encode(&digest(*hash, b""))),
        },
        _ => None,
    };

    let version = if params.contains_key("version") {
        get("version")
    } else {
        Some("1.0".to_string())
    };
    let mut oauth: Vec<(String, String)> = [
        ("oauth_consumer_key", get("consumerKey")),
        ("oauth_token", get("token")),
        ("oauth_signature_method", Some(signature_method.to_string())),
        (
            "oauth_timestamp",
            Some(get("timestamp").unwrap_or_else(|| now.timestamp().to_string())),
        ),
        (
            "oauth_nonce",
            Some(get("nonce").unwrap_or_else(|| random_from(NONCE_CHARS, 11))),
        ),
        ("oauth_version", version),
        ("oauth_body_hash", body_hash),
        ("oauth_callback", present("callback")),
        ("oauth_verifier", present("verifier")),
    ]
    .into_iter()
    .filter_map(|(key, value)| value.map(|value| (key.to_string(), value)))
    .filter(|(_, value)| keep_empty || !value.is_empty())
    .collect();

    let mut all: Vec<(String, String)> = parse_form(request.url.query().unwrap_or_default());
    all.extend(oauth.iter().cloned());
    all.extend(body_params);
    let base = base_string(request.method, request.url, &all);
    let secret_key = format!(
        "{}&{}",
        percent_encode(&get("consumerSecret").unwrap_or_default()),
        percent_encode(&get("tokenSecret").unwrap_or_default())
    );
    let signature = match method {
        Method::Plaintext => secret_key,
        Method::Hmac(hash) => base64_encode(&hmac(hash, secret_key.as_bytes(), base.as_bytes())),
        Method::Rsa(hash) => {
            let key = parse_private_key(&get("privateKey").unwrap_or_default())?;
            base64_encode(&sign_rsa_pkcs1(&key, hash, base.as_bytes())?)
        }
    };

    let reencoded: Vec<(String, String)> = parse_form(request.url.query().unwrap_or_default())
        .into_iter()
        .map(|(key, value)| (percent_encode(&key), percent_encode(&value)))
        .collect();
    oauth.push(("oauth_signature".to_string(), signature));

    if to_header {
        set_query(request.url, &reencoded);
        let header = authorization_header(
            get("realm").as_deref(),
            &oauth,
            flag(params, "disableHeaderEncoding", false),
        );
        request.headers.push(("Authorization".to_string(), header));
    } else {
        let mut pairs = reencoded;
        pairs.extend(
            oauth
                .iter()
                .map(|(key, value)| (percent_encode(key), percent_encode(value))),
        );
        set_query(request.url, &pairs);
    }
    Ok(())
}

fn parse_method(name: &str) -> Result<Method, String> {
    let (algorithm, hash) = name.split_once('-').unwrap_or((name, ""));
    let hash = match hash.to_ascii_uppercase().as_str() {
        "SHA1" => Some(HashKind::Sha1),
        "SHA256" => Some(HashKind::Sha256),
        "SHA512" => Some(HashKind::Sha512),
        _ => None,
    };
    match (algorithm.to_ascii_uppercase().as_str(), hash) {
        ("HMAC", Some(hash)) => Ok(Method::Hmac(hash)),
        ("RSA", Some(hash)) => Ok(Method::Rsa(hash)),
        ("PLAINTEXT", None) => Ok(Method::Plaintext),
        _ => Err(format!("unsupported OAuth 1.0 signature method '{name}'")),
    }
}

fn base_string(method: &str, url: &url::Url, parameters: &[(String, String)]) -> String {
    let base_url = format!(
        "{}://{}{}",
        url.scheme().to_ascii_lowercase(),
        host_with_port(url).to_ascii_lowercase(),
        url.path()
    );
    let mut sortable: Vec<(String, String)> = parameters
        .iter()
        .filter(|(key, _)| key != "oauth_signature")
        .map(|(key, value)| {
            let pair = (percent_encode(key), percent_encode(value));
            (
                format!("{} {}", pair.0, pair.1),
                format!("{}={}", pair.0, pair.1),
            )
        })
        .collect();
    sortable.sort_by(|a, b| a.0.cmp(&b.0));
    let normalized = sortable
        .into_iter()
        .map(|(_, pair)| pair)
        .collect::<Vec<_>>()
        .join("&");
    format!(
        "{}&{}&{}",
        percent_encode(&method.to_ascii_uppercase()),
        percent_encode(&base_url),
        percent_encode(&normalized)
    )
}

fn authorization_header(realm: Option<&str>, parameters: &[(String, String)], raw: bool) -> String {
    let encode = |text: &str| {
        if raw {
            text.to_string()
        } else {
            percent_encode(text)
        }
    };
    let mut fields = Vec::new();
    if let Some(realm) = realm.filter(|realm| !realm.trim().is_empty()) {
        fields.push(format!("realm=\"{}\"", encode(realm)));
    }
    for (key, value) in parameters {
        let value = value.trim();
        if value.is_empty() || !key.starts_with("oauth_") {
            continue;
        }
        fields.push(format!("{}=\"{}\"", encode(key), encode(value)));
    }
    format!("OAuth {}", fields.join(","))
}

#[cfg(test)]
mod tests {
    use base64::Engine;
    use rsa::pkcs8::DecodePrivateKey;
    use rsa::signature::Verifier;

    use super::super::testing::{params, Fixture, RSA_KEY};
    use super::base_string;

    fn twitter() -> (Fixture, crate::auth::Params) {
        let fixture = Fixture::new(
            "POST",
            "https://api.twitter.com/1.1/statuses/update.json?include_entities=true",
        )
        .with_header("Content-Type", "application/x-www-form-urlencoded")
        .with_body("status=Hello%20Ladies%20%2B%20Gentlemen%2C%20a%20signed%20OAuth%20request%21");
        let params = params(&[
            ("consumerKey", "xvz1evFS4wEEPTGEFPHBog"),
            (
                "consumerSecret",
                "kAcSOqF21Fu85e7zjz7ZN2U4ZRhfV3WpwPAoE3Z7kBw",
            ),
            (
                "token",
                "370773112-GmHxMAgYyLbNEtIKZeRNFsMKPR9EyMZeS9weJAEb",
            ),
            ("tokenSecret", "LswwdoUaIvS8ltyTt5jkRh4J50vUPVVHtR2YPi5kE"),
            ("signatureMethod", "HMAC-SHA1"),
            ("timestamp", "1318622958"),
            ("nonce", "kYjzVBB8Y0ZFabxSWbWovY3uYSQ2pTgmZeNu2VS4cg"),
            ("version", "1.0"),
            ("addParamsToHeader", "true"),
        ]);
        (fixture, params)
    }

    #[test]
    fn matches_twitter_documented_signature() {
        let (mut fixture, params) = twitter();
        fixture.sign("oauth1", &params).unwrap();
        assert_eq!(
            fixture.header("Authorization"),
            Some("OAuth oauth_consumer_key=\"xvz1evFS4wEEPTGEFPHBog\",oauth_token=\"370773112-GmHxMAgYyLbNEtIKZeRNFsMKPR9EyMZeS9weJAEb\",oauth_signature_method=\"HMAC-SHA1\",oauth_timestamp=\"1318622958\",oauth_nonce=\"kYjzVBB8Y0ZFabxSWbWovY3uYSQ2pTgmZeNu2VS4cg\",oauth_version=\"1.0\",oauth_signature=\"hCtSmYh%2BiHYCEqBWrE7C7hYmtUk%3D\"")
        );
    }

    #[test]
    fn twitter_base_string() {
        let url = url::Url::parse("https://api.twitter.com/1.1/statuses/update.json").unwrap();
        let parameters: Vec<(String, String)> = [
            ("include_entities", "true"),
            (
                "status",
                "Hello Ladies + Gentlemen, a signed OAuth request!",
            ),
            ("oauth_consumer_key", "xvz1evFS4wEEPTGEFPHBog"),
            ("oauth_nonce", "kYjzVBB8Y0ZFabxSWbWovY3uYSQ2pTgmZeNu2VS4cg"),
            ("oauth_signature_method", "HMAC-SHA1"),
            ("oauth_timestamp", "1318622958"),
            (
                "oauth_token",
                "370773112-GmHxMAgYyLbNEtIKZeRNFsMKPR9EyMZeS9weJAEb",
            ),
            ("oauth_version", "1.0"),
        ]
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
        assert_eq!(
            base_string("post", &url, &parameters),
            "POST&https%3A%2F%2Fapi.twitter.com%2F1.1%2Fstatuses%2Fupdate.json&include_entities%3Dtrue%26oauth_consumer_key%3Dxvz1evFS4wEEPTGEFPHBog%26oauth_nonce%3DkYjzVBB8Y0ZFabxSWbWovY3uYSQ2pTgmZeNu2VS4cg%26oauth_signature_method%3DHMAC-SHA1%26oauth_timestamp%3D1318622958%26oauth_token%3D370773112-GmHxMAgYyLbNEtIKZeRNFsMKPR9EyMZeS9weJAEb%26oauth_version%3D1.0%26status%3DHello%2520Ladies%2520%252B%2520Gentlemen%252C%2520a%2520signed%2520OAuth%2520request%2521"
        );
    }

    #[test]
    fn matches_rfc5849_example_with_realm() {
        let mut fixture = Fixture::new(
            "GET",
            "http://photos.example.net/photos?file=vacation.jpg&size=original",
        );
        fixture
            .sign(
                "oauth1",
                &params(&[
                    ("consumerKey", "dpf43f3p2l4k3l03"),
                    ("consumerSecret", "kd94hf93k423kf44"),
                    ("token", "nnch734d00sl2jdk"),
                    ("tokenSecret", "pfkkdhi9sl3r4s00"),
                    ("signatureMethod", "HMAC-SHA1"),
                    ("timestamp", "1191242096"),
                    ("nonce", "kllo9940pd9333jh"),
                    ("realm", "Photos"),
                ]),
            )
            .unwrap();
        let header = fixture.header("Authorization").unwrap();
        assert!(
            header.starts_with("OAuth realm=\"Photos\",oauth_consumer_key=\"dpf43f3p2l4k3l03\"")
        );
        assert!(header.ends_with("oauth_signature=\"tR3%2BTy81lMeYAr%2FFid0kMTYa%2FWM%3D\""));
    }

    #[test]
    fn query_mode_and_reencoding() {
        let mut fixture = Fixture::new(
            "GET",
            "http://photos.example.net/photos?file=vacation.jpg&size=original&oauth_nonce=stale",
        );
        fixture
            .sign(
                "oauth1",
                &params(&[
                    ("consumerKey", "dpf43f3p2l4k3l03"),
                    ("consumerSecret", "kd94hf93k423kf44"),
                    ("token", "nnch734d00sl2jdk"),
                    ("tokenSecret", "pfkkdhi9sl3r4s00"),
                    ("signatureMethod", "HMAC-SHA1"),
                    ("timestamp", "1191242096"),
                    ("nonce", "kllo9940pd9333jh"),
                    ("version", "1.0"),
                    ("addParamsToHeader", "false"),
                ]),
            )
            .unwrap();
        assert!(fixture.headers.is_empty());
        assert_eq!(
            fixture.url.query(),
            Some("file=vacation.jpg&size=original&oauth_consumer_key=dpf43f3p2l4k3l03&oauth_token=nnch734d00sl2jdk&oauth_signature_method=HMAC-SHA1&oauth_timestamp=1191242096&oauth_nonce=kllo9940pd9333jh&oauth_version=1.0&oauth_signature=tR3%2BTy81lMeYAr%2FFid0kMTYa%2FWM%3D")
        );
    }

    #[test]
    fn plaintext_and_body_hash() {
        let mut fixture = Fixture::new("POST", "https://example.com/r")
            .with_header("Content-Type", "application/json")
            .with_body("{}");
        fixture
            .sign(
                "oauth1",
                &params(&[
                    ("consumerKey", "ck"),
                    ("consumerSecret", "c s"),
                    ("tokenSecret", "t&s"),
                    ("signatureMethod", "PLAINTEXT"),
                    ("timestamp", "1"),
                    ("nonce", "n"),
                    ("includeBodyHash", "true"),
                ]),
            )
            .unwrap();
        assert_eq!(
            fixture.header("Authorization"),
            Some("OAuth oauth_consumer_key=\"ck\",oauth_signature_method=\"PLAINTEXT\",oauth_timestamp=\"1\",oauth_nonce=\"n\",oauth_version=\"1.0\",oauth_signature=\"c%2520s%26t%2526s\"")
        );

        let mut fixture = Fixture::new("POST", "https://example.com/r").with_body("{}");
        fixture
            .sign(
                "oauth1",
                &params(&[
                    ("consumerKey", "ck"),
                    ("consumerSecret", "cs"),
                    ("signatureMethod", "HMAC-SHA256"),
                    ("timestamp", "1"),
                    ("nonce", "n"),
                    ("includeBodyHash", "true"),
                ]),
            )
            .unwrap();
        assert!(fixture
            .header("Authorization")
            .unwrap()
            .contains("oauth_body_hash=\"RBNvo1WzZ4oRRq0W9%2BhknpT7T8If536DEMBg9hyq%2F4o%3D\""));
    }

    #[test]
    fn rsa_sha256_signature_verifies() {
        let mut fixture = Fixture::new("GET", "https://example.com/r?a=1");
        fixture
            .sign(
                "oauth1",
                &params(&[
                    ("consumerKey", "ck"),
                    ("privateKey", RSA_KEY),
                    ("signatureMethod", "RSA-SHA256"),
                    ("timestamp", "1"),
                    ("nonce", "n"),
                ]),
            )
            .unwrap();
        let header = fixture.header("Authorization").unwrap().to_string();
        let encoded = header
            .rsplit_once("oauth_signature=\"")
            .unwrap()
            .1
            .trim_end_matches('"');
        let signature = base64::engine::general_purpose::STANDARD
            .decode(crate::auth::support::percent_decode(encoded))
            .unwrap();
        let parameters: Vec<(String, String)> = [
            ("a", "1"),
            ("oauth_consumer_key", "ck"),
            ("oauth_signature_method", "RSA-SHA256"),
            ("oauth_timestamp", "1"),
            ("oauth_nonce", "n"),
            ("oauth_version", "1.0"),
        ]
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
        let base = base_string("GET", &fixture.url, &parameters);
        let public = rsa::RsaPrivateKey::from_pkcs8_pem(RSA_KEY)
            .unwrap()
            .to_public_key();
        rsa::pkcs1v15::VerifyingKey::<sha2::Sha256>::new(public)
            .verify(
                base.as_bytes(),
                &rsa::pkcs1v15::Signature::try_from(signature.as_slice()).unwrap(),
            )
            .unwrap();
    }
}
