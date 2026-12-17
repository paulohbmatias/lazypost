use chrono::{DateTime, TimeZone, Utc};

use super::support::header_value;
use super::{sign_at, Params, Signable};

pub(super) fn params(pairs: &[(&str, &str)]) -> Params {
    pairs
        .iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect()
}

pub(super) fn instant(text: &str) -> DateTime<Utc> {
    let naive = chrono::NaiveDateTime::parse_from_str(text, "%Y%m%dT%H%M%SZ").unwrap();
    Utc.from_utc_datetime(&naive)
}

pub(super) const RSA_KEY: &str = include_str!("testdata/rsa.pem");
pub(super) const RSA_PKCS1_KEY: &str = include_str!("testdata/rsa_pkcs1.pem");
pub(super) const EC256_KEY: &str = include_str!("testdata/ec256.pem");
pub(super) const EC384_KEY: &str = include_str!("testdata/ec384.pem");
pub(super) const EC521_KEY: &str = include_str!("testdata/ec521_sec1.pem");

pub(super) struct Fixture {
    pub method: String,
    pub url: url::Url,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
    pub now: DateTime<Utc>,
}

impl Fixture {
    pub fn new(method: &str, url: &str) -> Self {
        Self {
            method: method.to_string(),
            url: url::Url::parse(url).unwrap(),
            headers: Vec::new(),
            body: None,
            now: Utc::now(),
        }
    }

    pub fn with_header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_string(), value.to_string()));
        self
    }

    pub fn with_body(mut self, body: &str) -> Self {
        self.body = Some(body.as_bytes().to_vec());
        self
    }

    pub fn at(mut self, now: DateTime<Utc>) -> Self {
        self.now = now;
        self
    }

    pub fn sign(&mut self, kind: &str, params: &Params) -> Result<(), String> {
        let mut request = Signable {
            method: &self.method,
            url: &mut self.url,
            headers: &mut self.headers,
            body: self.body.as_deref(),
        };
        sign_at(kind, params, &mut request, self.now)
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        header_value(&self.headers, name)
    }
}
