use serde_yaml::Value;

use super::tokenize;
use crate::http::encode_query;
use crate::workspace::{
    ApiKeyLocation, Auth, AuthParams, BasicAuth, Body, ClientCertificate, Entry, KeyValues,
    RequestDef,
};

const IGNORED_FLAGS: &[&str] = &[
    "-s",
    "--silent",
    "-S",
    "--show-error",
    "-v",
    "--verbose",
    "-i",
    "--include",
    "-N",
    "--no-buffer",
    "-f",
    "--fail",
    "--fail-with-body",
    "--compressed",
    "--http1.0",
    "--http1.1",
    "--http2",
    "--http2-prior-knowledge",
    "--http3",
    "-O",
    "--remote-name",
    "-J",
    "--remote-header-name",
    "-#",
    "--progress-bar",
    "--no-progress-meter",
    "-q",
    "--disable",
    "--globoff",
    "-g",
    "--path-as-is",
    "--tr-encoding",
    "--raw",
    "-4",
    "--ipv4",
    "-6",
    "--ipv6",
    "--tcp-nodelay",
    "--no-keepalive",
    "--ssl-reqd",
    "--anyauth",
    "--basic",
    "--location-trusted",
    "-n",
    "--netrc",
    "--netrc-optional",
    "--negotiate",
    "-Z",
    "--parallel",
    "--create-dirs",
    "-l",
    "--list-only",
    "-a",
    "--append",
    "--no-sessionid",
    "--styled-output",
    "--no-styled-output",
    "--fail-early",
    "--retry-all-errors",
];

const IGNORED_WITH_VALUE: &[&str] = &[
    "-o",
    "--output",
    "-w",
    "--write-out",
    "-c",
    "--cookie-jar",
    "-D",
    "--dump-header",
    "--retry",
    "--retry-delay",
    "--retry-max-time",
    "--connect-timeout",
    "-K",
    "--config",
    "--limit-rate",
    "-U",
    "--proxy-user",
    "--capath",
    "--key-type",
    "--resolve",
    "--connect-to",
    "--interface",
    "-y",
    "--speed-time",
    "-Y",
    "--speed-limit",
    "--max-redirs",
    "--trace",
    "--trace-ascii",
    "--stderr",
    "--proto",
    "--proto-redir",
    "--ciphers",
    "--tls-max",
    "--local-port",
    "--dns-servers",
    "--expect100-timeout",
    "--keepalive-time",
    "--max-filesize",
    "--parallel-max",
    "-z",
    "--time-cond",
    "--unix-socket",
    "--abstract-unix-socket",
    "--preproxy",
    "--happy-eyeballs-timeout-ms",
    "--aws-sigv4",
    "--service-name",
    "-C",
    "--continue-at",
];

#[derive(Debug, Default)]
struct Parsed {
    url: Option<String>,
    method: Option<String>,
    headers: Vec<(String, String)>,
    data: Vec<Data>,
    form: Vec<Entry>,
    url_query: Vec<String>,
    get: bool,
    head: bool,
    user: Option<String>,
    digest: bool,
    ntlm: bool,
    bearer: Option<String>,
    insecure: bool,
    location: bool,
    timeout: Option<f64>,
    json: bool,
    proxy: Option<String>,
    ca: Option<String>,
    certificate: Option<ClientCertificate>,
    pkcs12: bool,
    ignored: Vec<String>,
}

impl Parsed {
    fn certificate_mut(&mut self) -> &mut ClientCertificate {
        self.certificate
            .get_or_insert_with(ClientCertificate::default)
    }
}

#[derive(Debug)]
enum Data {
    Text(String),
    Encoded(String),
    File { path: String },
}

pub struct CurlImport {
    pub request: RequestDef,
    pub warnings: Vec<String>,
}

pub fn parse(text: &str) -> Result<Vec<CurlImport>, String> {
    let commands = tokenize::commands(text)?;
    let curls: Vec<&Vec<String>> = commands
        .iter()
        .filter(|words| words.first().is_some_and(|w| is_curl(w)))
        .collect();
    if curls.is_empty() {
        return Err("no curl command found".into());
    }
    curls
        .into_iter()
        .map(|words| convert(&words[1..]))
        .collect()
}

pub fn looks_like_curl(text: &str) -> bool {
    text.split_whitespace().next().is_some_and(is_curl)
}

fn is_curl(word: &str) -> bool {
    let name = word
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(word)
        .to_lowercase();
    name == "curl" || name == "curl.exe"
}

fn takes_value(option: &str) -> bool {
    matches!(
        option,
        "-X" | "--request"
            | "-H"
            | "--header"
            | "-d"
            | "--data"
            | "--data-ascii"
            | "--data-raw"
            | "--data-binary"
            | "--data-urlencode"
            | "--json"
            | "-F"
            | "--form"
            | "--form-string"
            | "-u"
            | "--user"
            | "-A"
            | "--user-agent"
            | "-e"
            | "--referer"
            | "-b"
            | "--cookie"
            | "-m"
            | "--max-time"
            | "--url"
            | "--url-query"
            | "--oauth2-bearer"
            | "-r"
            | "--range"
            | "-T"
            | "--upload-file"
            | "-x"
            | "--proxy"
            | "--noproxy"
            | "--cacert"
            | "-E"
            | "--cert"
            | "--cert-type"
            | "--key"
            | "--pass"
    ) || IGNORED_WITH_VALUE.contains(&option)
}

fn split_options(words: &[String]) -> Result<Vec<(String, Option<String>)>, String> {
    let mut options = Vec::new();
    let mut index = 0;
    let mut literal = false;
    while index < words.len() {
        let word = &words[index];
        index += 1;
        if literal || !word.starts_with('-') || word == "-" {
            options.push((String::new(), Some(word.clone())));
            continue;
        }
        if word == "--" {
            literal = true;
            continue;
        }
        if word.starts_with("--") {
            if takes_value(word) {
                let value = words
                    .get(index)
                    .cloned()
                    .ok_or_else(|| format!("{word} needs a value"))?;
                index += 1;
                options.push((word.clone(), Some(value)));
            } else {
                options.push((word.clone(), None));
            }
            continue;
        }
        let mut letters = word[1..].char_indices();
        for (offset, letter) in letters.by_ref() {
            let option = format!("-{letter}");
            if takes_value(&option) {
                let rest = &word[1 + offset + letter.len_utf8()..];
                let value = if rest.is_empty() {
                    let value = words
                        .get(index)
                        .cloned()
                        .ok_or_else(|| format!("{option} needs a value"))?;
                    index += 1;
                    value
                } else {
                    rest.to_string()
                };
                options.push((option, Some(value)));
                break;
            }
            options.push((option, None));
        }
    }
    Ok(options)
}

fn convert(words: &[String]) -> Result<CurlImport, String> {
    let mut parsed = Parsed::default();
    for (option, value) in split_options(words)? {
        let value = value.unwrap_or_default();
        match option.as_str() {
            "" | "--url" => {
                if parsed.url.is_none() {
                    parsed.url = Some(value);
                } else {
                    parsed.ignored.push(format!("extra URL {value}"));
                }
            }
            "-X" | "--request" => parsed.method = Some(value.to_uppercase()),
            "-H" | "--header" => {
                if let Some((name, rest)) = value.split_once(':') {
                    if !rest.trim().is_empty() {
                        parsed
                            .headers
                            .push((name.trim().to_string(), rest.trim_start().to_string()));
                    }
                } else if let Some(name) = value.strip_suffix(';') {
                    parsed
                        .headers
                        .push((name.trim().to_string(), String::new()));
                }
            }
            "-d" | "--data" | "--data-ascii" => parsed.data.push(match value.strip_prefix('@') {
                Some(path) => Data::File {
                    path: path.to_string(),
                },
                None => Data::Text(value),
            }),
            "--data-raw" => parsed.data.push(Data::Text(value)),
            "--data-binary" => parsed.data.push(match value.strip_prefix('@') {
                Some(path) => Data::File {
                    path: path.to_string(),
                },
                None => Data::Text(value),
            }),
            "--data-urlencode" => parsed.data.push(Data::Encoded(urlencode_argument(&value))),
            "--json" => {
                parsed.json = true;
                parsed.data.push(match value.strip_prefix('@') {
                    Some(path) => Data::File {
                        path: path.to_string(),
                    },
                    None => Data::Text(value),
                });
            }
            "-F" | "--form" => parsed.form.push(form_entry(&value, false)),
            "--form-string" => parsed.form.push(form_entry(&value, true)),
            "-u" | "--user" => parsed.user = Some(value),
            "--digest" => parsed.digest = true,
            "--ntlm" | "--ntlm-wb" => parsed.ntlm = true,
            "--oauth2-bearer" => parsed.bearer = Some(value),
            "-A" | "--user-agent" => parsed.headers.push(("User-Agent".into(), value)),
            "-e" | "--referer" => parsed.headers.push((
                "Referer".into(),
                value.trim_end_matches(";auto").to_string(),
            )),
            "-b" | "--cookie" => {
                if value.contains('=') {
                    parsed.headers.push(("Cookie".into(), value));
                } else {
                    parsed.ignored.push(format!("cookie file {value}"));
                }
            }
            "-r" | "--range" => parsed
                .headers
                .push(("Range".into(), format!("bytes={value}"))),
            "-T" | "--upload-file" => {
                parsed.data.push(Data::File { path: value });
                parsed.method.get_or_insert_with(|| "PUT".into());
            }
            "-G" | "--get" => parsed.get = true,
            "-I" | "--head" => parsed.head = true,
            "-k" | "--insecure" => parsed.insecure = true,
            "-L" | "--location" => parsed.location = true,
            "-m" | "--max-time" => parsed.timeout = value.parse().ok(),
            "-x" | "--proxy" => parsed.proxy = Some(value),
            "--noproxy" if value == "*" => parsed.proxy = Some("none".into()),
            "--noproxy" => parsed.ignored.push(format!("--noproxy {value}")),
            "--cacert" => parsed.ca = Some(value),
            "-E" | "--cert" => parsed.certificate_mut().cert = Some(value),
            "--key" => parsed.certificate_mut().key = Some(value),
            "--pass" => parsed.certificate_mut().passphrase = Some(value),
            "--cert-type" => parsed.pkcs12 = value.eq_ignore_ascii_case("P12"),
            "--url-query" => parsed.url_query.push(urlencode_argument(&value)),
            other if IGNORED_FLAGS.contains(&other) => {}
            other if IGNORED_WITH_VALUE.contains(&other) => {
                parsed.ignored.push(format!("{other} {value}"))
            }
            other => parsed.ignored.push(other.to_string()),
        }
    }
    build(parsed)
}

fn urlencode_argument(argument: &str) -> String {
    let encode =
        |text: &str| url::form_urlencoded::byte_serialize(text.as_bytes()).collect::<String>();
    if let Some(content) = argument.strip_prefix('=') {
        return encode(content);
    }
    if let Some((name, content)) = argument.split_once('=') {
        return format!("{name}={}", encode(content));
    }
    if let Some((name, path)) = argument.split_once('@') {
        let prefix = if name.is_empty() {
            String::new()
        } else {
            format!("{name}=")
        };
        return format!("{prefix}{{{{file:{path}}}}}");
    }
    encode(argument)
}

fn form_entry(argument: &str, literal: bool) -> Entry {
    let (name, rest) = argument.split_once('=').unwrap_or((argument, ""));
    let mut entry = Entry::new(name, rest);
    if literal {
        return entry;
    }
    let mut pieces = rest.split(';');
    let first = pieces.next().unwrap_or_default();
    let (file, value) = match first.strip_prefix('@') {
        Some(path) => (true, path.to_string()),
        None => (false, first.strip_prefix('<').unwrap_or(first).to_string()),
    };
    for piece in pieces {
        if let Some(content_type) = piece.trim().strip_prefix("type=") {
            entry.content_type = Some(content_type.to_string());
        }
    }
    entry.value = Value::String(value);
    if file {
        entry.kind = Some("file".into());
    }
    entry
}

fn header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.as_str())
}

fn split_url(url: &str) -> (String, Vec<Entry>) {
    let (without_fragment, fragment) = match url.split_once('#') {
        Some((base, fragment)) => (base, format!("#{fragment}")),
        None => (url, String::new()),
    };
    let Some((base, query)) = without_fragment.split_once('?') else {
        return (url.to_string(), Vec::new());
    };
    let pairs: Vec<(String, String)> = query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| match pair.split_once('=') {
            Some((key, value)) => (key.to_string(), value.to_string()),
            None => (pair.to_string(), String::new()),
        })
        .collect();
    let lossless = query.split('&').all(|pair| pair.contains('=')) && encode_query(&pairs) == query;
    if !lossless {
        return (url.to_string(), Vec::new());
    }
    let entries = pairs
        .into_iter()
        .map(|(key, value)| Entry::new(key, value))
        .collect();
    (format!("{base}{fragment}"), entries)
}

fn request_name(method: &str, url: &str) -> String {
    let without_scheme = url.split_once("://").map(|(_, rest)| rest).unwrap_or(url);
    let path = without_scheme
        .find('/')
        .map(|index| &without_scheme[index..])
        .unwrap_or("/");
    let path = path.split(['?', '#']).next().unwrap_or("/");
    format!("{method} {path}")
}

fn build(parsed: Parsed) -> Result<CurlImport, String> {
    let url = parsed.url.clone().ok_or("the curl command has no URL")?;
    let mut warnings: Vec<String> = parsed
        .ignored
        .iter()
        .map(|option| format!("ignored {option}"))
        .collect();
    let mut headers = parsed.headers.clone();
    let has_body = !parsed.data.is_empty() || !parsed.form.is_empty();
    let mut url = url;
    if parsed.get && !parsed.data.is_empty() {
        let query = data_text(&parsed.data);
        url.push(if url.contains('?') { '&' } else { '?' });
        url.push_str(&query);
    }
    if !parsed.url_query.is_empty() {
        url.push(if url.contains('?') { '&' } else { '?' });
        url.push_str(&parsed.url_query.join("&"));
    }
    let method = parsed.method.clone().unwrap_or_else(|| {
        if parsed.head {
            "HEAD".into()
        } else if has_body && !parsed.get {
            "POST".into()
        } else {
            "GET".into()
        }
    });
    let (base_url, query) = split_url(&url);
    let mut request = RequestDef::new(&request_name(&method, &base_url), &method, &base_url);
    request.query = KeyValues::from_entries(query);

    if parsed.json {
        if header(&headers, "Content-Type").is_none() {
            headers.push(("Content-Type".into(), "application/json".into()));
        }
        if header(&headers, "Accept").is_none() {
            headers.push(("Accept".into(), "application/json".into()));
        }
    }
    if !parsed.form.is_empty() {
        let force_list = parsed
            .form
            .iter()
            .any(|e| e.is_file() || e.text().starts_with('@'));
        let values = if force_list {
            KeyValues::List(parsed.form.clone())
        } else {
            KeyValues::from_entries(parsed.form.clone())
        };
        request.body = Some(Body {
            multipart: Some(values),
            ..Body::default()
        });
    } else if !parsed.data.is_empty() && !parsed.get {
        request.body = Some(data_body(&parsed.data, &mut headers));
    }
    request.headers =
        KeyValues::from_entries(headers.into_iter().map(|(k, v)| Entry::new(k, v)).collect());
    request.auth = auth(&parsed, &mut warnings);
    if parsed.insecure {
        request.options.insecure = Some(true);
    }
    if !parsed.location {
        request.options.follow_redirects = None;
    }
    request.options.timeout = parsed.timeout;
    request.options.proxy = parsed.proxy.clone();
    request.options.ca = parsed.ca.clone();
    request.options.certificate = parsed
        .certificate
        .clone()
        .map(|certificate| split_certificate(certificate, parsed.pkcs12));
    Ok(CurlImport { request, warnings })
}

fn split_certificate(mut certificate: ClientCertificate, pkcs12: bool) -> ClientCertificate {
    if let Some(argument) = certificate.cert.take() {
        let split = argument
            .rsplit_once(':')
            .filter(|(path, rest)| path.len() > 1 && !rest.contains(['/', '\\']));
        let (path, passphrase) = match split {
            Some((path, passphrase)) => (path.to_string(), Some(passphrase.to_string())),
            None => (argument, None),
        };
        certificate.passphrase = certificate.passphrase.or(passphrase);
        let bundled = path.ends_with(".p12") || path.ends_with(".pfx");
        if pkcs12 || bundled {
            certificate.pfx = Some(path);
        } else {
            certificate.cert = Some(path);
        }
    }
    certificate
}

fn data_text(data: &[Data]) -> String {
    data.iter()
        .map(|item| match item {
            Data::Text(text) => text.clone(),
            Data::Encoded(text) => text.clone(),
            Data::File { path } => format!("{{{{file:{path}}}}}"),
        })
        .collect::<Vec<_>>()
        .join("&")
}

fn data_body(data: &[Data], headers: &mut Vec<(String, String)>) -> Body {
    if let [Data::File { path }] = data {
        if header(headers, "Content-Type").is_none() {
            headers.push((
                "Content-Type".into(),
                "application/x-www-form-urlencoded".into(),
            ));
        }
        return Body {
            file: Some(path.clone()),
            ..Body::default()
        };
    }
    let text = data_text(data);
    let content_type = header(headers, "Content-Type").map(str::to_lowercase);
    match content_type.as_deref() {
        None | Some("application/x-www-form-urlencoded") => {
            if let Some(form) = form_entries(&text) {
                headers.retain(|(k, _)| !k.eq_ignore_ascii_case("Content-Type"));
                return Body {
                    form: Some(KeyValues::from_entries(form)),
                    ..Body::default()
                };
            }
            if content_type.is_none() {
                headers.push((
                    "Content-Type".into(),
                    "application/x-www-form-urlencoded".into(),
                ));
            }
            Body {
                raw: Some(text),
                ..Body::default()
            }
        }
        Some(ct) => {
            let language = if ct.contains("json") {
                Some("json")
            } else if ct.contains("xml") {
                Some("xml")
            } else if ct.contains("html") {
                Some("html")
            } else if ct.contains("javascript") {
                Some("javascript")
            } else if ct.starts_with("text/") {
                Some("text")
            } else {
                None
            };
            if language.is_some() {
                headers
                    .retain(|(k, _)| !k.eq_ignore_ascii_case("Content-Type") || !standard_type(ct));
            }
            Body {
                raw: Some(text),
                language: language.map(str::to_string),
                ..Body::default()
            }
        }
    }
}

fn standard_type(content_type: &str) -> bool {
    matches!(
        content_type,
        "application/json"
            | "application/xml"
            | "text/html"
            | "application/javascript"
            | "text/plain"
    )
}

fn form_entries(text: &str) -> Option<Vec<Entry>> {
    if text.is_empty() {
        return None;
    }
    let mut entries = Vec::new();
    for pair in text.split('&') {
        let (key, value) = pair.split_once('=')?;
        let decode = |part: &str| -> Option<String> {
            let decoded: String = url::form_urlencoded::parse(format!("x={part}").as_bytes())
                .next()?
                .1
                .into_owned();
            Some(decoded)
        };
        let (key, value) = (decode(key)?, decode(value)?);
        entries.push(Entry::new(key, value));
    }
    let pairs: Vec<(String, String)> = entries.iter().map(|e| (e.key.clone(), e.text())).collect();
    let encoded = url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(pairs)
        .finish();
    (encoded == text.replace("%20", "+")).then_some(entries)
}

fn auth(parsed: &Parsed, warnings: &mut Vec<String>) -> Option<Auth> {
    if let Some(token) = &parsed.bearer {
        return Some(Auth {
            bearer: Some(token.clone()),
            ..Auth::default()
        });
    }
    let user = parsed.user.as_ref()?;
    let (username, password) = user.split_once(':').unwrap_or((user, ""));
    if parsed.digest || parsed.ntlm {
        let kind = if parsed.digest { "digest" } else { "ntlm" };
        let mut params = AuthParams::new();
        params.insert("username".into(), Value::String(username.into()));
        params.insert("password".into(), Value::String(password.into()));
        let mut auth = Auth::default();
        if let Some(slot) = auth.params_mut(kind) {
            *slot = Some(params);
        }
        return Some(auth);
    }
    if password.is_empty() && !user.contains(':') {
        warnings.push("curl would prompt for the password; it is left empty".into());
    }
    let _ = ApiKeyLocation::Header;
    Some(Auth {
        basic: Some(BasicAuth {
            username: username.into(),
            password: password.into(),
        }),
        ..Auth::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(text: &str) -> RequestDef {
        parse(text).unwrap().remove(0).request
    }

    #[test]
    fn json_post_from_chrome() {
        let request = one(
            "curl 'https://api.test/users?page=2&sort=name' \\\n  -H 'content-type: application/json' \\\n  -H 'authorization: Bearer abc' \\\n  --data-raw '{\"name\":\"Ana\"}' \\\n  --compressed",
        );
        assert_eq!(request.method, "POST");
        assert_eq!(request.url, "https://api.test/users");
        assert_eq!(
            request.query.pairs(),
            vec![("page".into(), "2".into()), ("sort".into(), "name".into())]
        );
        assert_eq!(
            request.headers.pairs(),
            vec![("authorization".into(), "Bearer abc".into())]
        );
        let body = request.body.unwrap();
        assert_eq!(body.raw.as_deref(), Some("{\"name\":\"Ana\"}"));
        assert_eq!(body.language.as_deref(), Some("json"));
        assert_eq!(request.name.as_deref(), Some("POST /users"));
    }

    #[test]
    fn form_data_auth_and_flags() {
        let request = one(
            "curl -sSL -k -u ana:secret -d 'a=1' -d 'b=two%20words' -m 5 https://api.test/login",
        );
        assert_eq!(
            request.body.unwrap().form.unwrap().pairs(),
            vec![("a".into(), "1".into()), ("b".into(), "two words".into())]
        );
        assert_eq!(request.auth.unwrap().basic.unwrap().password, "secret");
        assert_eq!(request.options.insecure, Some(true));
        assert_eq!(request.options.timeout, Some(5.0));
    }

    #[test]
    fn multipart_get_and_digest() {
        let request =
            one("curl -F 'file=@photo.png;type=image/png' -F 'note=hi' https://a.test/up");
        let parts = request.body.unwrap().multipart.unwrap().entries();
        assert!(parts[0].is_file());
        assert_eq!(parts[0].content_type.as_deref(), Some("image/png"));
        assert_eq!(parts[1].text(), "hi");

        let request = one("curl -G -d q=rust --digest -u u:p -XGET https://a.test/search");
        assert_eq!(request.query.pairs(), vec![("q".into(), "rust".into())]);
        assert!(request.body.is_none());
        assert!(request.auth.unwrap().digest.is_some());
    }

    #[test]
    fn keeps_queries_that_would_change_when_reencoded() {
        let request = one("curl 'https://a.test/x?q=a+b&flag'");
        assert_eq!(request.url, "https://a.test/x?q=a+b&flag");
        assert!(request.query.is_empty());
    }
}
