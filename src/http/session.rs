use std::path::Path;
use std::sync::Arc;

use super::cancel::Cancel;
use super::cookies::CookieJar;
use super::oauth2::TokenCache;
use super::stream::Live;

pub type SignIn = Arc<dyn Fn(&str) + Send + Sync>;

#[derive(Clone, Default)]
pub struct HttpSession {
    pub cookies: Arc<CookieJar>,
    pub tokens: Arc<TokenCache>,
    pub cancel: Cancel,
    pub sign_in: Option<SignIn>,
    pub live: Option<Live>,
}

impl HttpSession {
    pub fn new(root: &Path) -> HttpSession {
        HttpSession {
            tokens: Arc::new(TokenCache::load(root)),
            ..HttpSession::default()
        }
    }

    pub fn with_saved_cookies(self, text: &str) -> HttpSession {
        let _ = self.cookies.load_yaml(text);
        self
    }

    pub fn with_cancel(&self, cancel: Cancel) -> HttpSession {
        HttpSession {
            cancel,
            ..self.clone()
        }
    }

    pub fn with_live(&self, live: Option<Live>) -> HttpSession {
        HttpSession {
            live,
            ..self.clone()
        }
    }

    pub fn with_sign_in(&self, sign_in: SignIn) -> HttpSession {
        HttpSession {
            sign_in: Some(sign_in),
            ..self.clone()
        }
    }
}
