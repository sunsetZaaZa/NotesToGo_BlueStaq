//! Synthetic provider tests only. Real Rauthy qualification is separate.
use axum::{Json, Router, body::{Body, to_bytes}, extract::State, http::{Request, StatusCode}, routing::get};
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use notes_service::{authentication::{Failure, Provider, Settings}, router_with_services};
use serde_json::{Value, json};
use std::{sync::Arc, time::{Duration, SystemTime, UNIX_EPOCH}};
use tokio::sync::RwLock;
use tower::ServiceExt;

// Deliberately public deterministic test keys, never used by any deployment.
const TEST_PRIVATE_1: &str = "-----BEGIN PRIVATE KEY-----\nMC4CAQAwBQYDK2VwBCIEIAEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEB\n-----END PRIVATE KEY-----\n";
const TEST_PRIVATE_2: &str = "-----BEGIN PRIVATE KEY-----\nMC4CAQAwBQYDK2VwBCIEIAICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgIC\n-----END PRIVATE KEY-----\n";
const PUBLIC_1: &str = "iojj3XQJ8ZX9UtstPLpdcspnCb8dlBIb83SIAbQPb1w";
const PUBLIC_2: &str = "gTl3Dqh9F19Wo1Rmw0x-zMuNipG07jeiXfYPW4_Js5Q";

fn jwks(kid: &str, public: &str) -> Value {
    json!({"keys":[{"kid":kid,"kty":"OKP","crv":"Ed25519","alg":"EdDSA","use":"sig","x":public}]})
}

#[derive(Clone)]
struct Mock {
    issuer: String,
    keys: Arc<RwLock<Value>>,
}

async fn mock() -> (Mock, Arc<Provider>, tokio::task::JoinHandle<()>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let issuer = format!("http://{}/auth/v1/", listener.local_addr().unwrap());
    let state = Mock { issuer: issuer.clone(), keys: Arc::new(RwLock::new(jwks("one", PUBLIC_1))) };
    let router = Router::new()
        .route("/auth/v1/.well-known/openid-configuration", get(|State(s): State<Mock>| async move { Json(json!({"issuer":s.issuer,"jwks_uri":format!("{}oidc/certs",s.issuer)})) }))
        .route("/auth/v1/oidc/certs", get(|State(s): State<Mock>| async move { Json(s.keys.read().await.clone()) }))
        .with_state(state.clone());
    let task = tokio::spawn(async move { axum::serve(listener, router).await.unwrap(); });
    let provider = Arc::new(Provider::new(Settings::new(&issuer, None, "notes-cli", "notes-cli", "openid").unwrap()).unwrap());
    (state, provider, task)
}

fn claims(issuer: &str) -> Value {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    json!({"iss":issuer,"sub":"user-123","aud":"notes-cli","azp":"notes-cli","typ":"Bearer","scope":"openid","iat":now,"nbf":now,"exp":now+120})
}
fn signed(claims: &Value, kid: &str, typ: &str, private: &str) -> String {
    let mut header = Header::new(Algorithm::EdDSA);
    header.kid = Some(kid.into());
    header.typ = Some(typ.into());
    encode(&header, claims, &EncodingKey::from_ed_pem(private.as_bytes()).unwrap()).unwrap()
}

#[tokio::test]
async fn rejects_invalid_tokens_and_accepts_only_user_access() {
    let (mock, provider, task) = mock().await;
    let good = claims(&mock.issuer);
    let token = signed(&good, "one", "at+jwt", TEST_PRIVATE_1);
    assert_eq!(provider.authenticate(&token).await.unwrap().subject,"user-123");
    let mut bad = good.clone();
    for (field, value, expected) in [
        ("iss", json!("https://other.example/auth/v1/"), Failure::Invalid),
        ("aud", json!("other"), Failure::Invalid),
        ("azp", json!("other"), Failure::Invalid),
        ("typ", json!("Id"), Failure::Invalid),
        ("sub", json!("notes-cli"), Failure::Invalid),
        ("sub", json!(""), Failure::Invalid),
        ("scope", json!("profile"), Failure::Scope),
        ("exp", json!(1), Failure::Invalid),
        ("nbf", json!(u64::MAX/2), Failure::Invalid),
        ("iat", json!(1), Failure::Invalid),
        ("cnf", json!({"jkt":"not-a-bearer"}), Failure::Invalid),
    ] {
        bad[field] = value;
        assert_eq!(provider.authenticate(&signed(&bad,"one","at+jwt",TEST_PRIVATE_1)).await,Err(expected),"{field}");
        bad = good.clone();
    }
    for field in ["iss","sub","aud","azp","scope","exp","nbf","iat","typ"] {
        bad.as_object_mut().unwrap().remove(field);
        assert_eq!(provider.authenticate(&signed(&bad,"one","at+jwt",TEST_PRIVATE_1)).await,Err(Failure::Invalid),"missing {field}");
        bad = good.clone();
    }
    assert_eq!(provider.authenticate(&signed(&good,"one","JWT",TEST_PRIVATE_1)).await,Err(Failure::Invalid));
    assert_eq!(provider.authenticate(&signed(&good,"one","at+jwt",TEST_PRIVATE_2)).await,Err(Failure::Invalid));
    assert_eq!(provider.authenticate("malformed").await,Err(Failure::Invalid));
    let mut header = Header::new(Algorithm::HS256);
    header.kid = Some("one".into());
    header.typ = Some("at+jwt".into());
    let wrong = encode(&header,&good,&EncodingKey::from_secret(b"not the signing key")).unwrap();
    assert_eq!(provider.authenticate(&wrong).await,Err(Failure::Invalid));
    task.abort();
}

#[tokio::test]
async fn new_kid_refreshes_and_replaces_retired_keys() {
    let (mock, provider, task) = mock().await;
    let old = signed(&claims(&mock.issuer),"one","at+jwt",TEST_PRIVATE_1);
    assert!(provider.authenticate(&old).await.is_ok());
    *mock.keys.write().await = jwks("two",PUBLIC_2);
    let new = signed(&claims(&mock.issuer),"two","at+jwt",TEST_PRIVATE_2);
    assert_eq!(provider.authenticate(&new).await,Err(Failure::Invalid));
    tokio::time::sleep(Duration::from_secs(6)).await;
    assert!(provider.authenticate(&new).await.is_ok());
    assert_eq!(provider.authenticate(&old).await,Err(Failure::Invalid));
    task.abort();
}

#[tokio::test]
async fn probe_does_not_trust_headers_or_expose_identity_without_token() {
    let (mock, provider, task) = mock().await;
    let app = router_with_services(None, Some(provider));
    let response = app.clone().oneshot(Request::builder().uri("/api/v1/identity").header("x-forwarded-user","forged").body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(response.status(),StatusCode::UNAUTHORIZED);
    assert_eq!(response.headers()["www-authenticate"],"Bearer");
    let token = signed(&claims(&mock.issuer),"one","at+jwt",TEST_PRIVATE_1);
    let response = app.clone().oneshot(Request::builder().uri("/api/v1/identity").header("authorization",format!("Bearer {token}")).header("x-forwarded-user","forged").body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(response.status(),StatusCode::OK);
    let body: Value = serde_json::from_slice(&to_bytes(response.into_body(),4096).await.unwrap()).unwrap();
    assert_eq!(body,json!({"issuer":mock.issuer,"subject":"user-123"}));
    let response = app.oneshot(Request::builder().uri("/api/v1/identity").header("authorization",format!("Bearer {token}")).header("authorization",format!("Bearer {token}")).body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(response.status(),StatusCode::UNAUTHORIZED);
    task.abort();
}

#[test]
fn issuer_transport_cannot_be_overridden_to_arbitrary_http_hosts() {
    assert!(Settings::new("http://external.example/auth/v1/",None,"a","b","openid").is_err());
    assert!(Settings::new("https://external.example/auth/v1/",Some("http://rauthy:8080/auth/v1/"),"a","b","openid").is_err());
    assert!(Settings::new("http://localhost:8081/auth/v1",None,"a","b","openid").is_err());
    assert!(Settings::new("https://external.example/auth/v1/",None,"a","b","openid").is_ok());
}
