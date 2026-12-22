use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use chrono::Utc;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::auth::Params;
use crate::workspace::{write_private, STATE_DIR};

const TOKENS_FILE: &str = "tokens.yaml";
const EXPIRY_MARGIN_SECS: i64 = 30;
const IDENTITY: [&str; 9] = [
    "grant_type",
    "accessTokenUrl",
    "authUrl",
    "clientId",
    "scope",
    "username",
    "audience",
    "resource",
    "tokenRequestParams",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Token {
    pub access_token: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refresh_token: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<i64>,
}

impl Token {
    pub fn from_response(value: &Value) -> Option<Token> {
        let text = |key: &str| value.get(key).and_then(Value::as_str).map(str::to_string);
        let lifetime = value.get("expires_in").and_then(|seconds| {
            seconds
                .as_f64()
                .or_else(|| seconds.as_str()?.trim().parse().ok())
        });
        Some(Token {
            access_token: text("access_token").filter(|token| !token.is_empty())?,
            refresh_token: text("refresh_token"),
            expires_at: lifetime.map(|seconds| Utc::now().timestamp() + seconds as i64),
        })
    }

    pub fn is_expired(&self) -> bool {
        self.expires_at
            .is_some_and(|at| Utc::now().timestamp() + EXPIRY_MARGIN_SECS >= at)
    }
}

#[derive(Debug, Default)]
pub struct TokenCache {
    file: Option<PathBuf>,
    tokens: Mutex<IndexMap<String, Token>>,
}

impl TokenCache {
    pub fn load(root: &Path) -> TokenCache {
        let file = root.join(STATE_DIR).join(TOKENS_FILE);
        let tokens = fs::read_to_string(&file)
            .ok()
            .and_then(|text| serde_yaml::from_str(&text).ok())
            .unwrap_or_default();
        TokenCache {
            file: Some(file),
            tokens: Mutex::new(tokens),
        }
    }

    fn lock(&self) -> MutexGuard<'_, IndexMap<String, Token>> {
        self.tokens
            .lock()
            .unwrap_or_else(|error| error.into_inner())
    }

    pub fn get(&self, params: &Params) -> Option<Token> {
        self.lock().get(&key(params)).cloned()
    }

    pub fn store(&self, params: &Params, token: Token) {
        let mut tokens = self.lock();
        tokens.insert(key(params), token);
        self.save(&tokens);
    }

    pub fn clear(&self) {
        let mut tokens = self.lock();
        tokens.clear();
        self.save(&tokens);
    }

    fn save(&self, tokens: &IndexMap<String, Token>) {
        if let (Some(file), Ok(text)) = (&self.file, serde_yaml::to_string(tokens)) {
            let _ = write_private(file, &text);
        }
    }
}

fn key(params: &Params) -> String {
    let mut hasher = Sha256::new();
    for name in IDENTITY {
        hasher.update(params.get(name).map(String::as_str).unwrap_or_default());
        hasher.update([0]);
    }
    hex::encode(&hasher.finalize()[..16])
}
