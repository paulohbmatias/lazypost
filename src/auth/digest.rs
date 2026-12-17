use md5::{Digest, Md5};
use sha2::{Sha256, Sha512_256};

use super::support::{has_authorization, path_with_query, random_alphanumeric, value, value_or};
use super::{Params, Signable};

const FIRST_NONCE_COUNT: &str = "00000001";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DigestChallenge {
    pub realm: String,
    pub nonce: String,
    pub opaque: Option<String>,
    pub algorithm: Option<String>,
    pub qop: Vec<String>,
    pub stale: bool,
}

#[derive(Clone, Copy)]
enum Hash {
    Md5,
    Sha256,
    Sha512_256,
}

impl Hash {
    fn hex(self, data: &str) -> String {
        self.hex_bytes(data.as_bytes())
    }

    fn hex_bytes(self, data: &[u8]) -> String {
        match self {
            Self::Md5 => hex::encode(Md5::digest(data)),
            Self::Sha256 => hex::encode(Sha256::digest(data)),
            Self::Sha512_256 => hex::encode(Sha512_256::digest(data)),
        }
    }
}

pub(super) fn sign(params: &Params, request: &mut Signable) -> Result<(), String> {
    if value(params, "nonce").is_none() || has_authorization(request.headers) {
        return Ok(());
    }
    let uri = path_with_query(request.url);
    let header = digest_authorization(params, request.method, &uri, request.body, None)?;
    request.headers.push(("Authorization".to_string(), header));
    Ok(())
}

pub fn parse_digest_challenge(header: &str) -> Option<DigestChallenge> {
    let start = find_digest_scheme(header)?;
    let fields = parse_auth_params(&header[start..]);
    let field = |name: &str| {
        fields
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.clone())
    };
    Some(DigestChallenge {
        realm: field("realm").unwrap_or_default(),
        nonce: field("nonce")?,
        opaque: field("opaque"),
        algorithm: field("algorithm"),
        qop: field("qop")
            .map(|qop| {
                qop.split(',')
                    .map(|option| option.trim().to_string())
                    .filter(|option| !option.is_empty())
                    .collect()
            })
            .unwrap_or_default(),
        stale: field("stale").is_some_and(|stale| stale.eq_ignore_ascii_case("true")),
    })
}

pub fn digest_authorization(
    params: &Params,
    method: &str,
    uri: &str,
    body: Option<&[u8]>,
    challenge: Option<&DigestChallenge>,
) -> Result<String, String> {
    let username = value_or(params, "username", "");
    let password = value_or(params, "password", "");
    let realm = challenge.map_or_else(
        || value_or(params, "realm", "").to_string(),
        |c| c.realm.clone(),
    );
    let nonce = challenge.map_or_else(
        || value_or(params, "nonce", "").to_string(),
        |c| c.nonce.clone(),
    );
    if nonce.is_empty() {
        return Err("digest auth needs a nonce from the server challenge".to_string());
    }
    let opaque = challenge
        .and_then(|c| c.opaque.clone())
        .or_else(|| value(params, "opaque").map(str::to_string));
    let algorithm = value(params, "algorithm")
        .map(str::to_string)
        .or_else(|| challenge.and_then(|c| c.algorithm.clone()))
        .unwrap_or_else(|| "MD5".to_string());
    let (hash, session) = parse_algorithm(&algorithm)?;
    let requested = value(params, "qop").unwrap_or_default();
    let offered: Vec<String> = match challenge {
        Some(challenge) => challenge.qop.clone(),
        None => requested
            .split(',')
            .map(|qop| qop.trim().to_string())
            .collect(),
    };
    let qop = choose_qop(requested, &offered);
    let nonce_count = match challenge {
        Some(_) => FIRST_NONCE_COUNT.to_string(),
        None => value_or(params, "nonceCount", FIRST_NONCE_COUNT).to_string(),
    };
    let client_nonce = value(params, "clientNonce")
        .map(str::to_string)
        .unwrap_or_else(|| random_alphanumeric(8));

    let credentials = format!("{username}:{realm}:{password}");
    let a1 = if session {
        format!("{}:{nonce}:{client_nonce}", hash.hex(&credentials))
    } else {
        credentials
    };
    let a2 = if qop == Some("auth-int") {
        format!(
            "{method}:{uri}:{}",
            hash.hex_bytes(body.unwrap_or_default())
        )
    } else {
        format!("{method}:{uri}")
    };
    let (ha1, ha2) = (hash.hex(&a1), hash.hex(&a2));
    let response = match qop {
        Some(qop) => hash.hex(&format!(
            "{ha1}:{nonce}:{nonce_count}:{client_nonce}:{qop}:{ha2}"
        )),
        None => hash.hex(&format!("{ha1}:{nonce}:{ha2}")),
    };

    let mut fields = vec![
        format!("username=\"{username}\""),
        format!("realm=\"{realm}\""),
        format!("nonce=\"{nonce}\""),
        format!("uri=\"{uri}\""),
        format!("algorithm=\"{algorithm}\""),
    ];
    if let Some(qop) = qop {
        fields.push(format!("qop={qop}"));
    }
    if qop.is_some() || session {
        fields.push(format!("nc={nonce_count}"));
        fields.push(format!("cnonce=\"{client_nonce}\""));
    }
    fields.push(format!("response=\"{response}\""));
    if let Some(opaque) = opaque.filter(|opaque| !opaque.is_empty()) {
        fields.push(format!("opaque=\"{opaque}\""));
    }
    Ok(format!("Digest {}", fields.join(", ")))
}

fn parse_algorithm(name: &str) -> Result<(Hash, bool), String> {
    let lower = name.to_ascii_lowercase();
    let (base, session) = match lower.strip_suffix("-sess") {
        Some(base) => (base, true),
        None => (lower.as_str(), false),
    };
    let hash = match base {
        "md5" => Hash::Md5,
        "sha-256" => Hash::Sha256,
        "sha-512-256" => Hash::Sha512_256,
        _ => return Err(format!("Unsupported digest algorithm: {name}")),
    };
    Ok((hash, session))
}

fn choose_qop<'a>(requested: &str, offered: &'a [String]) -> Option<&'a str> {
    let supported = |qop: &str| qop == "auth" || qop == "auth-int";
    offered
        .iter()
        .map(String::as_str)
        .find(|qop| *qop == requested && supported(qop))
        .or_else(|| {
            offered
                .iter()
                .map(String::as_str)
                .find(|qop| *qop == "auth")
        })
        .or_else(|| {
            offered
                .iter()
                .map(String::as_str)
                .find(|qop| supported(qop))
        })
}

fn find_digest_scheme(header: &str) -> Option<usize> {
    let lower = header.to_ascii_lowercase();
    let mut offset = 0;
    while let Some(found) = lower[offset..].find("digest") {
        let start = offset + found;
        let end = start + "digest".len();
        let before_ok = lower[..start]
            .chars()
            .next_back()
            .is_none_or(|c| c == ',' || c.is_whitespace());
        let after_ok = lower[end..].chars().next().is_none_or(char::is_whitespace);
        if before_ok && after_ok {
            return Some(end);
        }
        offset = end;
    }
    None
}

fn parse_auth_params(input: &str) -> Vec<(String, String)> {
    let chars: Vec<char> = input.chars().collect();
    let mut fields = Vec::new();
    let mut index = 0;
    loop {
        while index < chars.len() && (chars[index] == ',' || chars[index].is_whitespace()) {
            index += 1;
        }
        let name_start = index;
        while index < chars.len()
            && !matches!(chars[index], '=' | ',')
            && !chars[index].is_whitespace()
        {
            index += 1;
        }
        if index == name_start {
            break;
        }
        let name: String = chars[name_start..index].iter().collect();
        while index < chars.len() && chars[index].is_whitespace() {
            index += 1;
        }
        if index >= chars.len() || chars[index] != '=' {
            break;
        }
        index += 1;
        while index < chars.len() && chars[index].is_whitespace() {
            index += 1;
        }
        let mut value = String::new();
        if index < chars.len() && chars[index] == '"' {
            index += 1;
            while index < chars.len() && chars[index] != '"' {
                if chars[index] == '\\' && index + 1 < chars.len() {
                    index += 1;
                }
                value.push(chars[index]);
                index += 1;
            }
            index += 1;
        } else {
            while index < chars.len() && chars[index] != ',' && !chars[index].is_whitespace() {
                value.push(chars[index]);
                index += 1;
            }
        }
        fields.push((name, value));
    }
    fields
}

#[cfg(test)]
mod tests {
    use super::super::testing::{params, Fixture};
    use super::{digest_authorization, parse_digest_challenge, DigestChallenge};

    const RFC7616_CHALLENGE: &str = "Digest realm=\"http-auth@example.org\", qop=\"auth, auth-int\", algorithm=SHA-256, nonce=\"7ypf/xlj9XXwfDPEoM4URrv/xwf94BcCAzFZH4GiTo0v\", opaque=\"FQhe/qaU925kfnzjCev0ciny7QMkPqMAFRtzCUYo5tdS\"";

    fn response_of(header: &str) -> &str {
        header
            .split("response=\"")
            .nth(1)
            .and_then(|rest| rest.split('"').next())
            .unwrap()
    }

    #[test]
    fn parses_rfc7616_challenge() {
        let challenge =
            parse_digest_challenge(&format!("Basic realm=\"x\", {RFC7616_CHALLENGE}")).unwrap();
        assert_eq!(
            challenge,
            DigestChallenge {
                realm: "http-auth@example.org".into(),
                nonce: "7ypf/xlj9XXwfDPEoM4URrv/xwf94BcCAzFZH4GiTo0v".into(),
                opaque: Some("FQhe/qaU925kfnzjCev0ciny7QMkPqMAFRtzCUYo5tdS".into()),
                algorithm: Some("SHA-256".into()),
                qop: vec!["auth".into(), "auth-int".into()],
                stale: false,
            }
        );
        assert!(parse_digest_challenge("Basic realm=\"x\"").is_none());
    }

    #[test]
    fn rfc7616_sha256_and_md5_examples() {
        let challenge = parse_digest_challenge(RFC7616_CHALLENGE).unwrap();
        let base = [
            ("username", "Mufasa"),
            ("password", "Circle of Life"),
            (
                "clientNonce",
                "f2/wE4q74E6zIJEtWaHKaf5wv/H5QzzpXusqGemxURZJ",
            ),
        ];
        let header = digest_authorization(
            &params(&base),
            "GET",
            "/dir/index.html",
            None,
            Some(&challenge),
        )
        .unwrap();
        assert_eq!(
            response_of(&header),
            "753927fa0e85d155564e2e272a28d1802ca10daf4496794697cf8db5856cb6c1"
        );
        assert_eq!(
            header,
            "Digest username=\"Mufasa\", realm=\"http-auth@example.org\", nonce=\"7ypf/xlj9XXwfDPEoM4URrv/xwf94BcCAzFZH4GiTo0v\", uri=\"/dir/index.html\", algorithm=\"SHA-256\", qop=auth, nc=00000001, cnonce=\"f2/wE4q74E6zIJEtWaHKaf5wv/H5QzzpXusqGemxURZJ\", response=\"753927fa0e85d155564e2e272a28d1802ca10daf4496794697cf8db5856cb6c1\", opaque=\"FQhe/qaU925kfnzjCev0ciny7QMkPqMAFRtzCUYo5tdS\""
        );
        let mut md5 = base.to_vec();
        md5.push(("algorithm", "MD5"));
        let header = digest_authorization(
            &params(&md5),
            "GET",
            "/dir/index.html",
            None,
            Some(&challenge),
        )
        .unwrap();
        assert_eq!(response_of(&header), "8ca523f5e9506fed4657c9700eebdbec");
    }

    #[test]
    fn rfc2617_example_through_sign() {
        let mut fixture = Fixture::new("GET", "http://www.nowhere.org/dir/index.html");
        fixture
            .sign(
                "digest",
                &params(&[
                    ("username", "Mufasa"),
                    ("password", "Circle Of Life"),
                    ("realm", "testrealm@host.com"),
                    ("nonce", "dcd98b7102dd2f0e8b11d0f600bfb0c093"),
                    ("opaque", "5ccc069c403ebaf9f0171e9517f40e41"),
                    ("qop", "auth"),
                    ("nonceCount", "00000001"),
                    ("clientNonce", "0a4f113b"),
                ]),
            )
            .unwrap();
        assert_eq!(
            fixture.header("Authorization"),
            Some("Digest username=\"Mufasa\", realm=\"testrealm@host.com\", nonce=\"dcd98b7102dd2f0e8b11d0f600bfb0c093\", uri=\"/dir/index.html\", algorithm=\"MD5\", qop=auth, nc=00000001, cnonce=\"0a4f113b\", response=\"6629fae49393a05397450978507c4ef1\", opaque=\"5ccc069c403ebaf9f0171e9517f40e41\"")
        );
    }

    #[test]
    fn sign_without_nonce_does_nothing() {
        let mut fixture = Fixture::new("GET", "http://example.com/");
        fixture
            .sign("digest", &params(&[("username", "u"), ("password", "p")]))
            .unwrap();
        assert!(fixture.headers.is_empty());
    }

    #[test]
    fn legacy_qop_less_and_session_variants() {
        let legacy = params(&[
            ("username", "Mufasa"),
            ("password", "Circle Of Life"),
            ("realm", "testrealm@host.com"),
            ("nonce", "dcd98b7102dd2f0e8b11d0f600bfb0c093"),
        ]);
        let header = digest_authorization(&legacy, "GET", "/dir/index.html", None, None).unwrap();
        assert_eq!(response_of(&header), "670fd8c2df070c60b045671b8b24ff02");
        assert!(!header.contains("cnonce"));

        let mut session = legacy.clone();
        session.insert("algorithm".into(), "SHA-512-256-sess".into());
        session.insert("qop".into(), "auth-int".into());
        session.insert("clientNonce".into(), "abc".into());
        let header = digest_authorization(&session, "POST", "/x", Some(b"body"), None).unwrap();
        assert!(header
            .contains("algorithm=\"SHA-512-256-sess\", qop=auth-int, nc=00000001, cnonce=\"abc\""));
        assert_eq!(response_of(&header).len(), 64);
        assert!(digest_authorization(
            &params(&[("nonce", "n"), ("algorithm", "SHA-1")]),
            "GET",
            "/",
            None,
            None
        )
        .is_err());
    }
}
