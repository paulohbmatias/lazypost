use chrono::{DateTime, Utc};

use super::support::{
    base64_encode, digest, has_authorization, header_value, hmac, host_with_port, path_with_query,
    value, HashKind,
};
use super::{Params, Signable};

const DEFAULT_MAX_BODY: usize = 131072;

pub(super) fn sign(
    params: &Params,
    request: &mut Signable,
    now: DateTime<Utc>,
) -> Result<(), String> {
    let (Some(access_token), Some(client_token), Some(client_secret)) = (
        value(params, "accessToken"),
        value(params, "clientToken"),
        value(params, "clientSecret"),
    ) else {
        return Ok(());
    };
    if has_authorization(request.headers) {
        return Ok(());
    }
    let host = match value(params, "baseURL") {
        Some(base) => base_host(base)?,
        None => host_with_port(request.url),
    };
    let nonce = value(params, "nonce")
        .map(str::to_string)
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let timestamp = value(params, "timestamp")
        .map(str::to_string)
        .unwrap_or_else(|| now.format("%Y%m%dT%H:%M:%S+0000").to_string());
    let max_body = value(params, "maxBodySize")
        .or_else(|| value(params, "maxBody"))
        .and_then(|text| text.trim().parse::<usize>().ok())
        .filter(|size| *size != 0)
        .unwrap_or(DEFAULT_MAX_BODY);
    let method = request.method.to_ascii_uppercase();
    let body_hash = match request.body.filter(|body| !body.is_empty()) {
        Some(body) if method == "POST" => {
            base64_encode(&digest(HashKind::Sha256, &body[..body.len().min(max_body)]))
        }
        _ => String::new(),
    };
    let auth_header = format!(
        "EG1-HMAC-SHA256 client_token={client_token};access_token={access_token};timestamp={timestamp};nonce={nonce};"
    );
    let data = [
        method,
        request.url.scheme().to_string(),
        host,
        path_with_query(request.url),
        canonical_headers(
            value(params, "headersToSign").unwrap_or_default(),
            request.headers,
        ),
        body_hash,
        auth_header.clone(),
    ]
    .join("\t");
    let signing_key = base64_encode(&hmac(
        HashKind::Sha256,
        client_secret.as_bytes(),
        timestamp.as_bytes(),
    ));
    let signature = base64_encode(&hmac(
        HashKind::Sha256,
        signing_key.as_bytes(),
        data.as_bytes(),
    ));
    request.headers.push((
        "Authorization".to_string(),
        format!("{auth_header}signature={signature}"),
    ));
    Ok(())
}

fn base_host(base: &str) -> Result<String, String> {
    let candidate = if base.contains("://") {
        base.to_string()
    } else {
        format!("http://{base}")
    };
    url::Url::parse(&candidate)
        .map(|url| host_with_port(&url))
        .map_err(|error| format!("invalid EdgeGrid base URL: {error}"))
}

fn canonical_headers(names: &str, headers: &[(String, String)]) -> String {
    names
        .split(',')
        .filter_map(|name| {
            let name = name.trim().to_ascii_lowercase();
            let value = header_value(headers, &name).filter(|value| !value.is_empty())?;
            let collapsed = value.split_whitespace().collect::<Vec<_>>().join(" ");
            Some(format!("{name}:{collapsed}"))
        })
        .collect::<Vec<_>>()
        .join("\t")
}

#[cfg(test)]
mod tests {
    use super::super::testing::{params, Fixture};

    fn akamai(extra: &[(&str, &str)]) -> crate::auth::Params {
        let mut params = params(&[
            (
                "clientSecret",
                "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx=",
            ),
            ("accessToken", "akab-access-token-xxx-xxxxxxxxxxxxxxxx"),
            ("clientToken", "akab-client-token-xxx-xxxxxxxxxxxxxxxx"),
            ("nonce", "nonce-xx-xxxx-xxxx-xxxx-xxxxxxxxxxxx"),
            ("timestamp", "20140321T19:34:21+0000"),
            ("headersToSign", "X-Test1,X-Test2,X-Test3"),
            ("maxBodySize", "2048"),
        ]);
        for (key, value) in extra {
            params.insert(key.to_string(), value.to_string());
        }
        params
    }

    const BASE: &str = "https://akaa-baseurl-xxxxxxxxxxx-xxxxxxxxxxxxx.luna.akamaiapis.net";
    const PREFIX: &str = "EG1-HMAC-SHA256 client_token=akab-client-token-xxx-xxxxxxxxxxxxxxxx;access_token=akab-access-token-xxx-xxxxxxxxxxxxxxxx;timestamp=20140321T19:34:21+0000;nonce=nonce-xx-xxxx-xxxx-xxxx-xxxxxxxxxxxx;signature=";

    fn signature(fixture: &Fixture) -> String {
        fixture
            .header("Authorization")
            .unwrap()
            .strip_prefix(PREFIX)
            .unwrap()
            .to_string()
    }

    #[test]
    fn akamai_simple_get() {
        let mut fixture = Fixture::new("GET", &format!("{BASE}/"));
        fixture.sign("edgegrid", &akamai(&[])).unwrap();
        assert_eq!(
            signature(&fixture),
            "tL+y4hxyHxgWVD30X3pWnGKHcPzmrIF+LThiAOhMxYU="
        );
    }

    #[test]
    fn akamai_get_with_querystring() {
        let mut fixture = Fixture::new("GET", &format!("{BASE}/testapi/v1/t1?p1=1&p2=2"));
        fixture.sign("edgegrid", &akamai(&[])).unwrap();
        assert_eq!(
            signature(&fixture),
            "hKDH1UlnQySSHjvIcZpDMbQHihTQ0XyVAKZaApabdeA="
        );
    }

    #[test]
    fn akamai_post_uses_passed_max_body() {
        let mut fixture = Fixture::new("POST", &format!("{BASE}/testapi/v1/t3"))
            .with_body("datadatadatadatadatadatadatadata");
        fixture.sign("edgegrid", &akamai(&[])).unwrap();
        assert_eq!(
            signature(&fixture),
            "hXm4iCxtpN22m4cbZb4lVLW5rhX8Ca82vCFqXzSTPe4="
        );
    }

    #[test]
    fn akamai_post_too_large() {
        let mut fixture = Fixture::new("POST", &format!("{BASE}/testapi/v1/t3"))
            .with_body("ddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd");
        fixture.sign("edgegrid", &akamai(&[])).unwrap();
        assert_eq!(
            signature(&fixture),
            "6Q6PiTipLae6n4GsSIDTCJ54bEbHUBp+4MUXrbQCBoY="
        );
    }

    #[test]
    fn akamai_post_length_equals_max_body() {
        let mut fixture = Fixture::new("POST", &format!("{BASE}/testapi/v1/t3"))
            .with_body("dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd");
        fixture.sign("edgegrid", &akamai(&[])).unwrap();
        assert_eq!(
            signature(&fixture),
            "6Q6PiTipLae6n4GsSIDTCJ54bEbHUBp+4MUXrbQCBoY="
        );
    }

    #[test]
    fn akamai_post_empty_body() {
        let mut fixture = Fixture::new("POST", &format!("{BASE}/testapi/v1/t6"));
        fixture.sign("edgegrid", &akamai(&[])).unwrap();
        assert_eq!(
            signature(&fixture),
            "1gEDxeQGD5GovIkJJGcBaKnZ+VaPtrc4qBUHixjsPCQ="
        );
    }

    #[test]
    fn akamai_simple_header_signing_with_get() {
        let mut fixture = Fixture::new("GET", &format!("{BASE}/testapi/v1/t4"))
            .with_header("X-Test1", "test-simple-header");
        fixture.sign("edgegrid", &akamai(&[])).unwrap();
        assert_eq!(
            signature(&fixture),
            "8F9AybcRw+PLxnvT+H0JRkjROrrUgsxJTnRXMzqvcwY="
        );
    }

    #[test]
    fn akamai_header_containing_spaces() {
        let mut fixture = Fixture::new("GET", &format!("{BASE}/testapi/v1/t4"))
            .with_header("X-Test1", "\"     test-header-with-spaces     \"");
        fixture.sign("edgegrid", &akamai(&[])).unwrap();
        assert_eq!(
            signature(&fixture),
            "ucq2AbjCNtobHfCTuS38fdkl5UDdWHZhQX46fYR8CqI="
        );
    }

    #[test]
    fn akamai_header_with_leading_and_interior_spaces() {
        let mut fixture = Fixture::new("GET", &format!("{BASE}/testapi/v1/t4"))
            .with_header("X-Test1", "     first-thing      second-thing");
        fixture.sign("edgegrid", &akamai(&[])).unwrap();
        assert_eq!(
            signature(&fixture),
            "WtnneL539UadAAOJwnsXvPqT4Kt6z7HMgBEwAFpt3+c="
        );
    }

    #[test]
    fn akamai_headers_out_of_order() {
        let mut fixture = Fixture::new("GET", &format!("{BASE}/testapi/v1/t4"))
            .with_header("X-Test2", "t2")
            .with_header("X-Test1", "t1")
            .with_header("X-Test3", "t3");
        fixture.sign("edgegrid", &akamai(&[])).unwrap();
        assert_eq!(
            signature(&fixture),
            "Wus73Nx8jOYM+kkBFF2q8D1EATRIMr0WLWwpLBgkBqY="
        );
    }

    #[test]
    fn akamai_extra_header() {
        let mut fixture = Fixture::new("GET", &format!("{BASE}/testapi/v1/t5"))
            .with_header("X-Test2", "t2")
            .with_header("X-Test1", "t1")
            .with_header("X-Test3", "t3")
            .with_header("X-Extra", "this won't be included");
        fixture.sign("edgegrid", &akamai(&[])).unwrap();
        assert_eq!(
            signature(&fixture),
            "Knd/jc0A5Ghhizjayr0AUUvl2MZjBpS3FDSzvtq4Ixc="
        );
    }

    #[test]
    fn akamai_put_test() {
        let mut fixture = Fixture::new("PUT", &format!("{BASE}/testapi/v1/t6"))
            .with_body("PPPPPPPPPPPPPPPPPPPPPPPPPPPPPPP");
        fixture.sign("edgegrid", &akamai(&[])).unwrap();
        assert_eq!(
            signature(&fixture),
            "GNBWEYSEWOLtu+7dD52da2C39aX/Jchpon3K/AmBqBU="
        );
    }

    #[test]
    fn base_url_overrides_host() {
        let mut direct = Fixture::new("GET", &format!("{BASE}/"));
        direct.sign("edgegrid", &akamai(&[])).unwrap();
        let mut proxied = Fixture::new("GET", "https://proxy.local/");
        proxied
            .sign("edgegrid", &akamai(&[("baseURL", BASE)]))
            .unwrap();
        assert_eq!(signature(&direct), signature(&proxied));
    }
}
