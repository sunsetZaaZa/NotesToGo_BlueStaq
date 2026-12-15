//! Rauthy OIDC resource-server boundary. No password or refresh token handling.
mod provider;
mod token;

use reqwest::Url;
use std::{env, sync::Arc};
pub use provider::Provider;
pub use token::Actor;

#[derive(Clone)]
pub struct Settings {
    issuer: Url,
    transport: Url,
    audience: String,
    client: String,
    scope: String,
}

impl Settings {
    pub fn from_env() -> Result<Option<Self>, &'static str> {
        let get = |key| match env::var(key) {
            Ok(v) => Ok(Some(v)),
            Err(env::VarError::NotPresent) => Ok(None),
            Err(_) => Err("invalid OIDC environment encoding"),
        };
        let issuer = get("NOTES_OIDC_ISSUER")?;
        let transport = get("NOTES_OIDC_DEV_TRANSPORT")?;
        let production = get("NOTES_ENV")?.as_deref() == Some("production");
        if production && (transport.is_some() || !issuer.as_deref().is_some_and(|v| v.starts_with("https://"))) {
            return Err("production requires canonical HTTPS OIDC issuer without development transport");
        }
        let audience = get("NOTES_OIDC_AUDIENCE")?;
        let client = get("NOTES_OIDC_CLIENT")?;
        let scope = get("NOTES_OIDC_SCOPE")?;
        let Some(issuer) = issuer else {
            if transport.is_some() || audience.is_some() || client.is_some() || scope.is_some() {
                return Err("OIDC issuer missing");
            }
            return Ok(None);
        };
        Self::new(&issuer, transport.as_deref(), audience.as_deref().unwrap_or("notes-cli"), client.as_deref().unwrap_or("notes-cli"), scope.as_deref().unwrap_or("openid")).map(Some)
    }

    pub fn new(issuer: &str, transport: Option<&str>, audience: &str, client: &str, scope: &str) -> Result<Self, &'static str> {
        let canonical = Url::parse(issuer).map_err(|_| "invalid issuer")?;
        if canonical.as_str() != issuer || canonical.path() != "/auth/v1/" || !clean(&canonical) {
            return Err("issuer must be canonical Rauthy /auth/v1/ URL");
        }
        let local = canonical.scheme() == "http" && matches!(canonical.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
        if canonical.scheme() != "https" && !local { return Err("OIDC requires HTTPS except loopback development"); }
        let transport = match transport {
            None => canonical.clone(),
            Some("http://rauthy:8080/auth/v1/") if local && issuer == "http://localhost:8081/auth/v1/" => Url::parse("http://rauthy:8080/auth/v1/").expect("constant URL"),
            Some(_) => return Err("invalid development-only OIDC transport"),
        };
        for value in [audience, client, scope] {
            if value.is_empty() || value.len() > 256 || value.chars().any(|c| c.is_whitespace() || c.is_control()) { return Err("invalid OIDC audience/client/scope"); }
        }
        Ok(Self { issuer: canonical, transport, audience: audience.into(), client: client.into(), scope: scope.into() })
    }

    fn endpoint(&self, public: &Url) -> Result<Url, Failure> {
        if !clean(public) || public.origin() != self.issuer.origin() || !public.path().starts_with(self.issuer.path()) {
            return Err(Failure::Unavailable);
        }
        let mut target = self.transport.clone();
        target.set_path(public.path());
        Ok(target)
    }
}

fn clean(url: &Url) -> bool {
    url.host().is_some() && url.username().is_empty() && url.password().is_none() && url.query().is_none() && url.fragment().is_none()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure { Invalid, Scope, Unavailable }
pub type SharedProvider = Arc<Provider>;
