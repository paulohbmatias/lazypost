use crate::http::{Handshake, PartValue, ResolvedBody, ResolvedRequest};

pub struct Field {
    pub name: String,
    pub value: String,
    pub is_file: bool,
    pub content_type: Option<String>,
}

pub enum Content {
    None,
    Text(String),
    File(String),
    Form(Vec<Field>),
}

pub struct Snippet {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub content: Content,
    pub warnings: Vec<String>,
}

fn is_content_type(name: &str) -> bool {
    name.eq_ignore_ascii_case("content-type")
}

impl Snippet {
    pub fn new(request: &ResolvedRequest) -> Snippet {
        let content = match &request.body {
            ResolvedBody::Empty => Content::None,
            ResolvedBody::Bytes(bytes) => {
                Content::Text(String::from_utf8_lossy(bytes).into_owned())
            }
            ResolvedBody::File(path) => Content::File(path.display().to_string()),
            ResolvedBody::Multipart(parts) => Content::Form(
                parts
                    .iter()
                    .map(|part| {
                        let (value, is_file) = match &part.value {
                            PartValue::Text(text) => (text.clone(), false),
                            PartValue::File(path) => (path.display().to_string(), true),
                        };
                        Field {
                            name: part.name.clone(),
                            value,
                            is_file,
                            content_type: part.content_type.clone(),
                        }
                    })
                    .collect(),
            ),
        };
        let is_form = matches!(content, Content::Form(_));
        Snippet {
            method: request.method.clone(),
            url: request.url.clone(),
            headers: request
                .headers
                .iter()
                .filter(|(name, _)| !(is_form && is_content_type(name)))
                .cloned()
                .collect(),
            content,
            warnings: warnings(request),
        }
    }

    pub fn content_type(&self) -> Option<&str> {
        self.headers
            .iter()
            .find(|(name, _)| is_content_type(name))
            .map(|(_, value)| value.as_str())
    }

    pub fn other_headers(&self) -> impl Iterator<Item = &(String, String)> {
        self.headers
            .iter()
            .filter(|(name, _)| !is_content_type(name))
    }
}

fn warnings(request: &ResolvedRequest) -> Vec<String> {
    let mut warnings = Vec::new();
    let auth = match &request.handshake {
        Some(Handshake::Digest(_)) => Some("Digest authentication"),
        Some(Handshake::Ntlm(_)) => Some("NTLM authentication"),
        Some(Handshake::OAuth2(_)) => Some("the OAuth 2 token (get it first)"),
        None => None,
    };
    let options = &request.options;
    let missing = [
        auth,
        options
            .insecure
            .unwrap_or(false)
            .then_some("skipping the certificate check"),
        options.ca.is_some().then_some("the CA file"),
        options
            .certificate
            .is_some()
            .then_some("the client certificate"),
        options.proxy.is_some().then_some("the proxy"),
        options.timeout.is_some().then_some("the timeout"),
        (options.follow_redirects == Some(false)).then_some("not following redirects"),
    ];
    let missing: Vec<&str> = missing.into_iter().flatten().collect();
    if !missing.is_empty() {
        warnings.push(format!("not in the code: {}", missing.join(", ")));
    }
    warnings
}
