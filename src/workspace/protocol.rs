#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Protocol {
    Http,
    WebSocket,
    Grpc,
}

impl Protocol {
    pub fn of(url: &str) -> Protocol {
        match url.trim().split_once("://").map(|(scheme, _)| scheme) {
            Some("ws" | "wss") => Protocol::WebSocket,
            Some("grpc" | "grpcs") => Protocol::Grpc,
            _ => Protocol::Http,
        }
    }

    pub fn label(self) -> Option<&'static str> {
        match self {
            Protocol::Http => None,
            Protocol::WebSocket => Some("WS"),
            Protocol::Grpc => Some("GRPC"),
        }
    }

    pub fn verb(url: &str, method: &str) -> String {
        match Protocol::of(url).label() {
            Some(label) => label.to_string(),
            None => method.to_uppercase(),
        }
    }
}
