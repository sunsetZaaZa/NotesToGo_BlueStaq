use super::{Failure, Settings};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use jsonwebtoken::{Algorithm, DecodingKey, Header, Validation, decode, decode_header};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Actor {
    pub issuer: String,
    pub subject: String,
    #[serde(skip_serializing)]
    pub verified_email: Option<String>,
}

#[derive(Deserialize)]
struct Claims {
    iss: String,
    sub: String,
    azp: String,
    typ: String,
    scope: String,
    iat: u64,
    exp: u64,
    nbf: u64,
    #[serde(default)]
    cnf: Option<serde_json::Value>,
    #[serde(default)]
    email: Option<String>,
    #[serde(default)]
    email_verified: Option<bool>,
}

pub(super) fn header(token: &str) -> Result<Header, Failure> {
    if token.len() > 16384 || token.split('.').count() != 3 { return Err(Failure::Invalid); }
    let encoded = token.split('.').next().ok_or(Failure::Invalid)?;
    let bytes = URL_SAFE_NO_PAD.decode(encoded).map_err(|_| Failure::Invalid)?;
    let raw: serde_json::Value = serde_json::from_slice(&bytes).map_err(|_| Failure::Invalid)?;
    let map = raw.as_object().ok_or(Failure::Invalid)?;
    if ["crit", "b64", "jwk", "jku", "x5u", "x5c"].iter().any(|key| map.contains_key(*key)) {
        return Err(Failure::Invalid);
    }
    let header = decode_header(token).map_err(|_| Failure::Invalid)?;
    if header.alg != Algorithm::EdDSA || header.typ.as_deref() != Some("at+jwt") ||
        header.kid.as_ref().is_none_or(|k| k.is_empty() || k.len() > 128) {
        return Err(Failure::Invalid);
    }
    Ok(header)
}

pub(super) fn verify(token: &str, key: &DecodingKey, settings: &Settings) -> Result<Actor, Failure> {
    let mut validation = Validation::new(Algorithm::EdDSA);
    validation.set_issuer(&[settings.issuer.as_str()]);
    validation.set_audience(&[settings.audience.as_str()]);
    validation.set_required_spec_claims(&["exp", "nbf", "iss", "aud", "sub"]);
    validation.validate_nbf = true;
    validation.leeway = 0;
    let claims = decode::<Claims>(token, key, &validation).map_err(|_| Failure::Invalid)?.claims;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|_| Failure::Unavailable)?.as_secs();
    // Only user bearer tokens issued to the dedicated public client. Never accept DPoP as bearer.
    if claims.typ != "Bearer" || claims.azp != settings.client || claims.sub == settings.client || claims.cnf.is_some() ||
        claims.sub.is_empty() || claims.sub.len() > 256 || claims.sub.chars().any(char::is_control) ||
        claims.iat > now.saturating_add(5) || claims.nbf > now || claims.exp <= now ||
        claims.exp <= claims.iat || claims.exp - claims.iat > 300 {
        return Err(Failure::Invalid);
    }
    if !claims.scope.split_ascii_whitespace().any(|s| s == settings.scope) { return Err(Failure::Scope); }
    let verified_email = if claims.email_verified == Some(true) && claims.scope.split_ascii_whitespace().any(|s| s == "email") {
        claims.email.filter(|email| email.len() <= 320 && email.contains('@') && !email.chars().any(|c| c.is_control() || c.is_whitespace()))
    } else { None };
    Ok(Actor { issuer: claims.iss, subject: claims.sub, verified_email })
}
