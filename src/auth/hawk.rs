use chrono::{DateTime, Utc};

use super::support::{
    base64_encode, digest, flag, has_authorization, header_value, hmac, path_with_query,
    random_alphanumeric, value, value_or, HashKind,
};
use super::{Params, Signable};

struct Artifacts<'a> {
    timestamp: &'a str,
    nonce: &'a str,
    method: &'a str,
    resource: &'a str,
    host: &'a str,
    port: u16,
    hash: Option<&'a str>,
    ext: Option<&'a str>,
    app: Option<&'a str>,
    dlg: Option<&'a str>,
}

pub(super) fn sign(
    params: &Params,
    request: &mut Signable,
    now: DateTime<Utc>,
) -> Result<(), String> {
    let (Some(id), Some(key)) = (value(params, "authId"), value(params, "authKey")) else {
        return Ok(());
    };
    if has_authorization(request.headers) {
        return Ok(());
    }
    let algorithm = parse_algorithm(value_or(params, "algorithm", "sha256"))?;
    let nonce = value(params, "nonce")
        .map(str::to_string)
        .unwrap_or_else(|| random_alphanumeric(6));
    let timestamp = value(params, "timestamp")
        .and_then(|text| text.trim().parse::<i64>().ok())
        .filter(|seconds| *seconds != 0)
        .unwrap_or_else(|| now.timestamp())
        .to_string();
    let hash = match request.body.filter(|body| !body.is_empty()) {
        Some(body) if flag(params, "includePayloadHash", false) => Some(payload_hash(
            algorithm,
            header_value(request.headers, "Content-Type"),
            body,
        )),
        _ => None,
    };
    let resource = path_with_query(request.url);
    let host = request.url.host_str().unwrap_or_default().to_string();
    let artifacts = Artifacts {
        timestamp: &timestamp,
        nonce: &nonce,
        method: request.method,
        resource: &resource,
        host: &host,
        port: request.url.port_or_known_default().unwrap_or(443),
        hash: hash.as_deref(),
        ext: value(params, "extraData"),
        app: value(params, "app"),
        dlg: value(params, "delegation"),
    };
    request.headers.push((
        "Authorization".to_string(),
        header(id, key, algorithm, &artifacts),
    ));
    Ok(())
}

fn parse_algorithm(name: &str) -> Result<HashKind, String> {
    match name {
        "sha256" => Ok(HashKind::Sha256),
        "sha1" => Ok(HashKind::Sha1),
        other => Err(format!("unsupported Hawk algorithm '{other}'")),
    }
}

fn payload_hash(algorithm: HashKind, content_type: Option<&str>, payload: &[u8]) -> String {
    let media = content_type
        .and_then(|value| value.split(';').next())
        .map(|value| value.trim().to_ascii_lowercase())
        .unwrap_or_default();
    let mut data = format!("hawk.1.payload\n{media}\n").into_bytes();
    data.extend_from_slice(payload);
    data.push(b'\n');
    base64_encode(&digest(algorithm, &data))
}

fn header(id: &str, key: &str, algorithm: HashKind, artifacts: &Artifacts) -> String {
    let mut normalized = format!(
        "hawk.1.header\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n",
        artifacts.timestamp,
        artifacts.nonce,
        artifacts.method.to_ascii_uppercase(),
        artifacts.resource,
        artifacts.host.to_ascii_lowercase(),
        artifacts.port,
        artifacts.hash.unwrap_or_default()
    );
    if let Some(ext) = artifacts.ext {
        normalized.push_str(&ext.replacen('\\', "\\\\", 1).replacen('\n', "\\n", 1));
    }
    normalized.push('\n');
    if let Some(app) = artifacts.app {
        normalized.push_str(&format!("{app}\n{}\n", artifacts.dlg.unwrap_or_default()));
    }
    let mac = base64_encode(&hmac(algorithm, key.as_bytes(), normalized.as_bytes()));
    let mut header = format!(
        "Hawk id=\"{id}\", ts=\"{}\", nonce=\"{}\"",
        artifacts.timestamp, artifacts.nonce
    );
    if let Some(hash) = artifacts.hash {
        header.push_str(&format!(", hash=\"{hash}\""));
    }
    if let Some(ext) = artifacts.ext {
        header.push_str(&format!(
            ", ext=\"{}\"",
            ext.replace('\\', "\\\\").replace('"', "\\\"")
        ));
    }
    header.push_str(&format!(", mac=\"{mac}\""));
    if let Some(app) = artifacts.app {
        header.push_str(&format!(", app=\"{app}\""));
        if let Some(dlg) = artifacts.dlg {
            header.push_str(&format!(", dlg=\"{dlg}\""));
        }
    }
    header
}

#[cfg(test)]
mod tests {
    use super::super::support::HashKind;
    use super::super::testing::{params, Fixture};
    use super::payload_hash;

    fn readme_params() -> crate::auth::Params {
        params(&[
            ("authId", "dh37fgj492je"),
            ("authKey", "werxhqb98rpaxn39848xrunpaw3489ruxnpa98w4rxn"),
            ("algorithm", "sha256"),
            ("timestamp", "1353832234"),
            ("nonce", "j4h3g2"),
            ("extraData", "some-app-ext-data"),
        ])
    }

    #[test]
    fn matches_hawk_readme_header() {
        let mut fixture = Fixture::new("GET", "http://example.com:8000/resource/1?b=1&a=2");
        fixture.sign("hawk", &readme_params()).unwrap();
        assert_eq!(
            fixture.header("Authorization"),
            Some("Hawk id=\"dh37fgj492je\", ts=\"1353832234\", nonce=\"j4h3g2\", ext=\"some-app-ext-data\", mac=\"6R4rV5iE+NPoym+WwjeHzjAGXUtLNIxmo1vpMofpLAE=\"")
        );
    }

    #[test]
    fn matches_hawk_readme_payload_validation() {
        assert_eq!(
            payload_hash(
                HashKind::Sha256,
                Some("text/plain"),
                b"Thank you for flying Hawk"
            ),
            "Yi9LfIIFRtBEPt74PVmbTF/xVAwPn7ub15ePICfgnuY="
        );
        let mut params = readme_params();
        params.insert("includePayloadHash".into(), "true".into());
        let mut fixture = Fixture::new("POST", "http://example.com:8000/resource/1?b=1&a=2")
            .with_header("Content-Type", "text/plain")
            .with_body("Thank you for flying Hawk");
        fixture.sign("hawk", &params).unwrap();
        assert_eq!(
            fixture.header("Authorization"),
            Some("Hawk id=\"dh37fgj492je\", ts=\"1353832234\", nonce=\"j4h3g2\", hash=\"Yi9LfIIFRtBEPt74PVmbTF/xVAwPn7ub15ePICfgnuY=\", ext=\"some-app-ext-data\", mac=\"aSe1DERmZuRl3pI36/9BdZmnErTw3sNzOOAUlfeKjVw=\"")
        );
    }

    #[test]
    fn app_and_dlg_are_appended() {
        let mut params = readme_params();
        params.insert("app".into(), "my-app".into());
        params.insert("delegation".into(), "d1".into());
        let mut fixture = Fixture::new("GET", "https://example.com/r");
        fixture.sign("hawk", &params).unwrap();
        assert!(fixture
            .header("Authorization")
            .unwrap()
            .ends_with(", app=\"my-app\", dlg=\"d1\""));
    }

    #[test]
    fn skips_without_credentials_and_rejects_bad_algorithm() {
        let mut fixture = Fixture::new("GET", "https://example.com/r");
        fixture.sign("hawk", &params(&[("authId", "x")])).unwrap();
        assert!(fixture.headers.is_empty());
        assert!(fixture
            .sign(
                "hawk",
                &params(&[("authId", "x"), ("authKey", "k"), ("algorithm", "md5")])
            )
            .is_err());
    }
}
