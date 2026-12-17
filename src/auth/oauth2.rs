use super::support::{has_authorization, replace_query_param, value, value_or};
use super::{Params, Signable};

pub(super) fn sign(params: &Params, request: &mut Signable) -> Result<(), String> {
    let Some(token) = value(params, "accessToken") else {
        return Ok(());
    };
    if value_or(params, "tokenType", "bearer").eq_ignore_ascii_case("mac") {
        return Ok(());
    }
    match value_or(params, "addTokenTo", "header") {
        "queryParams" => replace_query_param(request.url, "access_token", token),
        "header" if !has_authorization(request.headers) => {
            let prefix = params
                .get("headerPrefix")
                .map_or("Bearer", |prefix| prefix.trim());
            let value = if prefix.is_empty() {
                token.to_string()
            } else {
                format!("{prefix} {token}")
            };
            request.headers.push(("Authorization".to_string(), value));
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::testing::{params, Fixture};

    #[test]
    fn adds_bearer_header_by_default() {
        let mut fixture = Fixture::new("GET", "https://api.test/items");
        fixture
            .sign("oauth2", &params(&[("accessToken", "abc")]))
            .unwrap();
        assert_eq!(fixture.header("authorization"), Some("Bearer abc"));
    }

    #[test]
    fn honours_custom_and_empty_prefix() {
        let mut fixture = Fixture::new("GET", "https://api.test/items");
        fixture
            .sign(
                "oauth2",
                &params(&[("accessToken", "abc"), ("headerPrefix", " Token ")]),
            )
            .unwrap();
        assert_eq!(fixture.header("Authorization"), Some("Token abc"));
        let mut fixture = Fixture::new("GET", "https://api.test/items");
        fixture
            .sign(
                "oauth2",
                &params(&[("accessToken", "abc"), ("headerPrefix", "")]),
            )
            .unwrap();
        assert_eq!(fixture.header("Authorization"), Some("abc"));
    }

    #[test]
    fn keeps_existing_authorization_header() {
        let mut fixture = Fixture::new("GET", "https://api.test/items");
        fixture
            .headers
            .push(("AUTHORIZATION".into(), "Basic x".into()));
        fixture
            .sign("oauth2", &params(&[("accessToken", "abc")]))
            .unwrap();
        assert_eq!(fixture.headers.len(), 1);
        assert_eq!(fixture.header("Authorization"), Some("Basic x"));
    }

    #[test]
    fn replaces_access_token_query_param() {
        let mut fixture = Fixture::new("GET", "https://api.test/items?a=1&access_token=old");
        fixture
            .sign(
                "oauth2",
                &params(&[("accessToken", "new token"), ("addTokenTo", "queryParams")]),
            )
            .unwrap();
        assert_eq!(fixture.url.query(), Some("a=1&access_token=new%20token"));
        assert!(fixture.headers.is_empty());
    }

    #[test]
    fn skips_without_token() {
        let mut fixture = Fixture::new("GET", "https://api.test/items");
        fixture.sign("oauth2", &params(&[])).unwrap();
        assert!(fixture.headers.is_empty());
    }
}
