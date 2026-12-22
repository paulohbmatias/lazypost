mod browser;
mod cache;
mod grant;
#[cfg(test)]
mod tests;

pub use cache::{Token, TokenCache};

use super::resolve::{Handshake, ResolvedRequest};
use super::session::HttpSession;
use crate::auth::{self, Params, Signable};
use grant::{Grant, Settings};

pub fn is_requested(params: &Params) -> bool {
    let filled = |key: &str| params.get(key).is_some_and(|value| !value.is_empty());
    !filled("accessToken") && (filled("accessTokenUrl") || filled("authUrl"))
}

pub fn authorize(request: &mut ResolvedRequest, session: &HttpSession) -> Result<(), String> {
    let Some(Handshake::OAuth2(params)) = request.handshake.clone() else {
        return Ok(());
    };
    let token = obtain(&params, request, session).map_err(|error| format!("OAuth 2: {error}"))?;
    attach(request, &params, &token)
}

pub fn apply_cached(request: &mut ResolvedRequest, tokens: &TokenCache) -> bool {
    let Some(Handshake::OAuth2(params)) = request.handshake.clone() else {
        return true;
    };
    tokens
        .get(&params)
        .filter(|token| !token.is_expired())
        .is_some_and(|token| attach(request, &params, &token).is_ok())
}

fn attach(request: &mut ResolvedRequest, params: &Params, token: &Token) -> Result<(), String> {
    let mut params = params.clone();
    params.insert("accessToken".into(), token.access_token.clone());
    let mut url = url::Url::parse(&request.url).map_err(|error| error.to_string())?;
    auth::sign(
        "oauth2",
        &params,
        &mut Signable {
            method: &request.method,
            url: &mut url,
            headers: &mut request.headers,
            body: None,
        },
    )?;
    request.url = url.to_string();
    request.handshake = None;
    Ok(())
}

fn obtain(
    params: &Params,
    request: &ResolvedRequest,
    session: &HttpSession,
) -> Result<Token, String> {
    let settings = Settings::new(params, &request.options, session);
    let cached = session.tokens.get(params);
    if let Some(token) = cached.as_ref().filter(|token| !token.is_expired()) {
        return Ok(token.clone());
    }
    let refreshed = cached
        .and_then(|token| token.refresh_token)
        .and_then(|refresh| settings.refresh(&refresh).ok());
    let token = match refreshed {
        Some(token) => token,
        None => match settings.grant()? {
            Grant::ClientCredentials => settings.client_credentials()?,
            Grant::Password => settings.password()?,
            Grant::AuthorizationCode { pkce } => browser::authorization_code(&settings, pkce)?,
            Grant::Implicit => browser::implicit(&settings)?,
        },
    };
    session.tokens.store(params, token.clone());
    Ok(token)
}
