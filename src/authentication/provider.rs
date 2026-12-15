use super::{Actor, Failure, Settings, token};
use jsonwebtoken::DecodingKey;
use reqwest::{Client, Url};
use serde::{Deserialize, de::DeserializeOwned};
use std::{collections::HashMap, time::{Duration, Instant}};
use tokio::sync::Mutex;

const CACHE_TTL: Duration = Duration::from_secs(60);
const RETRY_INTERVAL: Duration = Duration::from_secs(5);
const MAX_DOCUMENT_BYTES: usize = 256 * 1024;
const MAX_KEYS: usize = 64;

#[derive(Deserialize)]
struct Discovery { issuer: String, jwks_uri: UrlString }
#[derive(Deserialize)]
struct UrlString(String);
#[derive(Deserialize)]
struct Jwks { keys: Vec<Jwk> }
#[derive(Deserialize)]
struct Jwk {
    kid: String,
    kty: String,
    alg: Option<String>,
    crv: Option<String>,
    x: Option<String>,
    #[serde(rename = "use")]
    usage: Option<String>,
    key_ops: Option<Vec<String>>,
}
#[derive(Default)]
struct Cache {
    keys: HashMap<String, DecodingKey>,
    loaded: Option<Instant>,
    attempted: Option<Instant>,
}

pub struct Provider {
    settings: Settings,
    client: Client,
    cache: Mutex<Cache>,
}
impl Provider {
    pub fn new(settings: Settings) -> Result<Self, &'static str> {
        let client = Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(2))
            .timeout(Duration::from_secs(3))
            .build().map_err(|_| "unable to initialize OIDC HTTP client")?;
        Ok(Self { settings, client, cache: Mutex::new(Cache::default()) })
    }

    async fn get<T: DeserializeOwned>(&self, public: &Url) -> Result<T, Failure> {
        let url = self.settings.endpoint(public)?;
        let mut response = self.client.get(url).send().await.map_err(|_| Failure::Unavailable)?;
        if !response.status().is_success() || response.content_length().is_some_and(|n| n > MAX_DOCUMENT_BYTES as u64) {
            return Err(Failure::Unavailable);
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| Failure::Unavailable)? {
            if chunk.len() > MAX_DOCUMENT_BYTES - bytes.len() { return Err(Failure::Unavailable); }
            bytes.extend_from_slice(&chunk);
        }
        serde_json::from_slice(&bytes).map_err(|_| Failure::Unavailable)
    }

    async fn load(&self) -> Result<HashMap<String, DecodingKey>, Failure> {
        let discovery = self.settings.issuer.join(".well-known/openid-configuration").map_err(|_| Failure::Unavailable)?;
        let doc: Discovery = self.get(&discovery).await?;
        if doc.issuer != self.settings.issuer.as_str() { return Err(Failure::Unavailable); }
        let url = Url::parse(&doc.jwks_uri.0).map_err(|_| Failure::Unavailable)?;
        let doc: Jwks = self.get(&url).await?;
        if doc.keys.len() > MAX_KEYS { return Err(Failure::Unavailable); }
        let mut keys = HashMap::new();
        for key in doc.keys {
            if key.kty != "OKP" || key.crv.as_deref() != Some("Ed25519") ||
                key.alg.as_deref().is_some_and(|a| a != "EdDSA") ||
                key.usage.as_deref().is_some_and(|u| u != "sig") ||
                key.key_ops.as_ref().is_some_and(|ops| !ops.iter().any(|op| op == "verify")) { continue; }
            if key.kid.is_empty() || key.kid.len() > 128 { return Err(Failure::Unavailable); }
            let x = key.x.ok_or(Failure::Unavailable)?;
            if x.len() != 43 { return Err(Failure::Unavailable); }
            let decoded = DecodingKey::from_ed_components(&x).map_err(|_| Failure::Unavailable)?;
            if keys.insert(key.kid, decoded).is_some() { return Err(Failure::Unavailable); }
        }
        if keys.is_empty() { return Err(Failure::Unavailable); }
        Ok(keys)
    }

    async fn lookup(&self, kid: Option<&str>) -> Result<Option<DecodingKey>, Failure> {
        // One bounded refresh at a time; unknown kids cannot trigger unbounded outbound calls.
        let mut cache = self.cache.lock().await;
        let fresh = cache.loaded.is_some_and(|t| t.elapsed() < CACHE_TTL);
        if fresh && (kid.is_none() || kid.is_some_and(|k| cache.keys.contains_key(k))) {
            return Ok(kid.and_then(|k| cache.keys.get(k).cloned()));
        }
        if cache.attempted.is_some_and(|t| t.elapsed() < RETRY_INTERVAL) {
            return Err(if fresh { Failure::Invalid } else { Failure::Unavailable });
        }
        cache.attempted = Some(Instant::now());
        match self.load().await {
            Ok(keys) => { cache.keys = keys; cache.loaded = Some(Instant::now()); }
            Err(err) => {
                // Never accept stale keys after TTL. Existing unexpired cache may be reused
                // only for known keys; the unknown-key request itself fails closed.
                return Err(err);
            }
        }
        match kid {
            Some(k) => cache.keys.get(k).cloned().map(Some).ok_or(Failure::Invalid),
            None => Ok(None),
        }
    }

    pub async fn ready(&self) -> bool { self.lookup(None).await.is_ok() }

    pub async fn authenticate(&self, bearer: &str) -> Result<Actor, Failure> {
        let hdr = token::header(bearer)?;
        let key = self.lookup(hdr.kid.as_deref()).await?.ok_or(Failure::Invalid)?;
        token::verify(bearer, &key, &self.settings)
    }
}
