use std::sync::{Mutex, MutexGuard};

use chrono::DateTime;
use cookie_store::{Cookie, CookieDomain, CookieExpiration, CookieStore, RawCookie};
use indexmap::IndexMap;
use reqwest::header::HeaderValue;
use url::Url;

const HTTP_DATE: &str = "%a, %d %b %Y %H:%M:%S GMT";

type Document = IndexMap<String, Vec<String>>;

#[derive(Debug, Default)]
pub struct CookieJar(Mutex<CookieStore>);

impl CookieJar {
    fn store(&self) -> MutexGuard<'_, CookieStore> {
        self.0.lock().unwrap_or_else(|error| error.into_inner())
    }

    pub fn clear(&self) {
        self.store().clear();
    }

    pub fn len(&self) -> usize {
        self.store().iter_unexpired().count()
    }

    pub fn to_yaml(&self) -> String {
        let mut document = Document::new();
        for cookie in self.store().iter_unexpired() {
            document
                .entry(host_of(cookie))
                .or_default()
                .push(set_cookie(cookie));
        }
        if document.is_empty() {
            return String::new();
        }
        document.sort_keys();
        document.values_mut().for_each(|cookies| cookies.sort());
        serde_yaml::to_string(&document).unwrap_or_default()
    }

    pub fn load_yaml(&self, text: &str) -> Result<(), String> {
        let store = parse(text)?;
        *self.store() = store;
        Ok(())
    }
}

pub fn validate(text: &str) -> Result<(), String> {
    parse(text).map(drop)
}

fn parse(text: &str) -> Result<CookieStore, String> {
    let mut store = CookieStore::default();
    if text.trim().is_empty() {
        return Ok(store);
    }
    let document: Option<Document> = serde_yaml::from_str(text)
        .map_err(|error| format!("expected hosts with a list of cookies: {error}"))?;
    for (host, cookies) in document.unwrap_or_default() {
        let url =
            Url::parse(&format!("https://{host}/")).map_err(|error| format!("{host}: {error}"))?;
        for cookie in cookies {
            if !cookie.split(';').next().unwrap_or("").contains('=') {
                return Err(format!("{host}: expected name=value, got '{cookie}'"));
            }
            match store.parse(&cookie, &url) {
                Ok(_) | Err(cookie_store::CookieError::Expired) => {}
                Err(error) => return Err(format!("{host}: {cookie}: {error}")),
            }
        }
    }
    Ok(store)
}

fn host_of(cookie: &Cookie) -> String {
    match &cookie.domain {
        CookieDomain::HostOnly(host) | CookieDomain::Suffix(host) => host.clone(),
        CookieDomain::NotPresent | CookieDomain::Empty => String::new(),
    }
}

fn set_cookie(cookie: &Cookie) -> String {
    let mut text = format!("{}={}", cookie.name(), cookie.value());
    let path: &str = cookie.path.as_ref();
    text.push_str(&format!("; Path={path}"));
    if let CookieDomain::Suffix(domain) = &cookie.domain {
        text.push_str(&format!("; Domain={domain}"));
    }
    if let CookieExpiration::AtUtc(at) = &cookie.expires {
        if let Some(at) = DateTime::from_timestamp(at.unix_timestamp(), 0) {
            text.push_str(&format!("; Expires={}", at.format(HTTP_DATE)));
        }
    }
    if cookie.secure().unwrap_or(false) {
        text.push_str("; Secure");
    }
    if cookie.http_only().unwrap_or(false) {
        text.push_str("; HttpOnly");
    }
    if let Some(same_site) = cookie.same_site() {
        text.push_str(&format!("; SameSite={same_site}"));
    }
    text
}

impl reqwest::cookie::CookieStore for CookieJar {
    fn set_cookies(&self, headers: &mut dyn Iterator<Item = &HeaderValue>, url: &Url) {
        let cookies = headers.filter_map(|value| {
            let text = value.to_str().ok()?;
            RawCookie::parse(text.to_string()).ok()
        });
        self.store().store_response_cookies(cookies, url);
    }

    fn cookies(&self, url: &Url) -> Option<HeaderValue> {
        let header = self
            .store()
            .get_request_values(url)
            .map(|(name, value)| format!("{name}={value}"))
            .collect::<Vec<_>>()
            .join("; ");
        if header.is_empty() {
            return None;
        }
        HeaderValue::from_str(&header).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reqwest::cookie::CookieStore as _;

    fn sent(jar: &CookieJar, url: &str) -> String {
        jar.cookies(&Url::parse(url).unwrap())
            .map(|value| value.to_str().unwrap().to_string())
            .unwrap_or_default()
    }

    #[test]
    fn round_trips_through_yaml() {
        let jar = CookieJar::default();
        let headers = [
            HeaderValue::from_static("session=abc; Path=/; HttpOnly; Secure; SameSite=Lax"),
            HeaderValue::from_static("lang=pt; Domain=example.com; Max-Age=3600"),
        ];
        jar.set_cookies(
            &mut headers.iter(),
            &Url::parse("https://api.example.com/login").unwrap(),
        );
        let yaml = jar.to_yaml();
        assert!(yaml.contains("Expires="), "{yaml}");
        assert!(!yaml.contains("Max-Age"), "{yaml}");
        let copy = CookieJar::default();
        copy.load_yaml(&yaml).unwrap();
        assert_eq!(copy.to_yaml(), yaml);
        assert_eq!(copy.len(), 2);
        assert_eq!(sent(&copy, "https://www.example.com/"), "lang=pt");
        assert_eq!(sent(&copy, "http://api.example.com/"), "lang=pt");
        assert!(sent(&copy, "https://api.example.com/").contains("session=abc"));
    }

    #[test]
    fn accepts_hand_written_cookies_and_explains_mistakes() {
        let jar = CookieJar::default();
        jar.load_yaml("localhost:\n  - token=1\n").unwrap();
        assert_eq!(sent(&jar, "http://localhost:8080/a/b"), "token=1");
        assert!(validate("localhost:\n  - token\n").is_err());
        assert!(validate("localhost: token=1\n").is_err());
        assert!(validate("a.com:\n  - x=1; Domain=b.com\n").is_err());
        assert!(validate("").is_ok());
    }
}
