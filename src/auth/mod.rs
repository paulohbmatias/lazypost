mod asap;
mod awsv4;
mod digest;
mod edgegrid;
mod hawk;
mod jws;
mod jwt;
mod keys;
mod oauth1;
mod oauth2;
mod support;
#[cfg(test)]
mod testing;

use chrono::{DateTime, Utc};

pub use digest::{digest_authorization, parse_digest_challenge};

pub type Params = indexmap::IndexMap<String, String>;

pub struct Signable<'a> {
    pub method: &'a str,
    pub url: &'a mut url::Url,
    pub headers: &'a mut Vec<(String, String)>,
    pub body: Option<&'a [u8]>,
}

pub fn sign(kind: &str, params: &Params, request: &mut Signable) -> Result<(), String> {
    sign_at(kind, params, request, Utc::now())
}

fn sign_at(
    kind: &str,
    params: &Params,
    request: &mut Signable,
    now: DateTime<Utc>,
) -> Result<(), String> {
    match kind {
        "oauth2" => oauth2::sign(params, request),
        "awsv4" => awsv4::sign(params, request, now),
        "jwt" => jwt::sign(params, request),
        "oauth1" => oauth1::sign(params, request, now),
        "hawk" => hawk::sign(params, request, now),
        "edgegrid" => edgegrid::sign(params, request, now),
        "asap" => asap::sign(params, request, now),
        "digest" => digest::sign(params, request),
        "ntlm" => Err("NTLM auth is not supported yet".to_string()),
        _ => Err(format!("unsupported auth type '{kind}'")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unknown_and_ntlm() {
        let mut url = url::Url::parse("https://example.com/").unwrap();
        let mut headers = Vec::new();
        let mut request = Signable {
            method: "GET",
            url: &mut url,
            headers: &mut headers,
            body: None,
        };
        let params = Params::new();
        assert_eq!(
            sign("nope", &params, &mut request),
            Err("unsupported auth type 'nope'".to_string())
        );
        assert_eq!(
            sign("ntlm", &params, &mut request),
            Err("NTLM auth is not supported yet".to_string())
        );
    }
}
