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

#[tokio::test]
async fn verified_email_is_only_taken_from_signed_scoped_claims() {
    let (mock,provider,task)=mock().await;
    let mut c=claims(&mock.issuer);
    c["email"]=json!("example@example.invalid"); c["email_verified"]=json!(true);
    assert!(provider.authenticate(&signed(&c,"one","at+jwt",TEST_PRIVATE_1)).await.unwrap().verified_email.is_none());
    c["scope"]=json!("openid email");
    assert_eq!(provider.authenticate(&signed(&c,"one","at+jwt",TEST_PRIVATE_1)).await.unwrap().verified_email.as_deref(),Some("example@example.invalid"));
    c["email_verified"]=json!(false);
    assert!(provider.authenticate(&signed(&c,"one","at+jwt",TEST_PRIVATE_1)).await.unwrap().verified_email.is_none());
    task.abort();
}

async fn api(app:&Router, method:&str, uri:&str, token:&str, body:Option<Value>, expected:StatusCode)->Value {
    let request=Request::builder().method(method).uri(uri).header("authorization",format!("Bearer {token}")).header("content-type","application/json")
        .body(body.map(|v|Body::from(v.to_string())).unwrap_or_else(Body::empty)).unwrap();
    let response=app.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(),expected,"{method} {uri}");
    assert_eq!(response.headers()["cache-control"],"no-store");
    let bytes=to_bytes(response.into_body(),65536).await.unwrap();
    if bytes.is_empty() {Value::Null} else {serde_json::from_slice(&bytes).unwrap()}
}

#[tokio::test]
#[ignore = "requires disposable PostgreSQL migrated through NOTE-04; synthetic OIDC, not real Rauthy"]
async fn users_teams_invites_and_isolation() {
    use notes_service::database::{runtime_pool,schema_ready};
    use sqlx::{Connection,PgConnection};
    assert_eq!(std::env::var("NOTES_TEST_FRESH_DATABASE").as_deref(),Ok("1"));
    let pool=runtime_pool().unwrap().unwrap(); assert!(schema_ready(&pool).await);
    let (mock,provider,task)=mock().await; let app=router_with_services(Some(pool.clone()),Some(provider));
    let token=|sub:&str,verified:bool| {let mut c=claims(&mock.issuer);c["sub"]=json!(sub);c["scope"]=json!("openid email");c["email"]=json!("same@example.invalid");c["email_verified"]=json!(verified);signed(&c,"one","at+jwt",TEST_PRIVATE_1)};
    let a=token("alice",true);let b=token("bob",true);let c=token("charlie",false);
    let me="/api/v1/users/me";
    let (alice,again)=tokio::join!(api(&app,"GET",me,&a,None,StatusCode::OK),api(&app,"GET",me,&a,None,StatusCode::OK));
    assert_eq!(alice["id"],again["id"]);
    let bob=api(&app,"GET",me,&b,None,StatusCode::OK).await; let charlie=api(&app,"GET",me,&c,None,StatusCode::OK).await;
    assert_ne!(alice["id"],bob["id"]); assert!(charlie["verifiedEmail"].is_null());
    api(&app,"PATCH",me,&a,Some(json!({"expectedVersion":1,"displayName":"Alice","preferences":{"theme":"dark"}})),StatusCode::OK).await;
    api(&app,"PATCH",me,&a,Some(json!({"expectedVersion":1,"displayName":"stale"})),StatusCode::CONFLICT).await;
    api(&app,"PATCH",me,&a,Some(json!({"expectedVersion":2,"enabled":true})),StatusCode::BAD_REQUEST).await;
    let directory=format!("/api/v1/users/directory?exact={}",bob["id"].as_str().unwrap());
    assert_eq!(api(&app,"GET",&directory,&a,None,StatusCode::OK).await["items"],json!([]));
    let teams="/api/v1/teams";
    let team=api(&app,"POST",teams,&a,Some(json!({"name":"Engineering"})),StatusCode::CREATED).await;
    let id=team["id"].as_str().unwrap();let path=format!("{teams}/{id}");let invites=format!("{path}/invitations");let members=format!("{path}/members");let accept="/api/v1/team-invitations/accept";
    api(&app,"GET",&path,&b,None,StatusCode::NOT_FOUND).await;
    assert_eq!(api(&app,"GET",teams,&b,None,StatusCode::OK).await["items"],json!([]));
    api(&app,"PATCH",&path,&a,Some(json!({"expectedVersion":1,"description":"team"})),StatusCode::OK).await;
    let inv=api(&app,"POST",&invites,&a,Some(json!({"targetUserId":bob["id"],"role":"admin"})),StatusCode::CREATED).await;
    let payload=json!({"token":inv["token"]});
    api(&app,"POST",accept,&c,Some(payload.clone()),StatusCode::NOT_FOUND).await;
    let accepted=api(&app,"POST",accept,&b,Some(payload.clone()),StatusCode::OK).await; assert_eq!(accepted["role"],"admin");
    api(&app,"POST",accept,&b,Some(payload),StatusCode::NOT_FOUND).await;
    assert_eq!(api(&app,"GET",&directory,&a,None,StatusCode::OK).await["items"][0]["id"],bob["id"]);
    let listed=api(&app,"GET",&invites,&a,None,StatusCode::OK).await; assert!(listed["items"][0].get("token").is_none());
    api(&app,"POST",&invites,&b,Some(json!({"email":"same@example.invalid","role":"admin"})),StatusCode::FORBIDDEN).await;
    let email_inv=api(&app,"POST",&invites,&b,Some(json!({"email":"same@example.invalid","role":"member"})),StatusCode::CREATED).await;
    api(&app,"POST",accept,&c,Some(json!({"token":email_inv["token"]})),StatusCode::NOT_FOUND).await;
    let revoke=format!("{invites}/{}",email_inv["id"].as_str().unwrap());
    api(&app,"DELETE",&revoke,&b,None,StatusCode::NO_CONTENT).await;
    let invite_c=api(&app,"POST",&invites,&b,Some(json!({"targetUserId":charlie["id"],"role":"member"})),StatusCode::CREATED).await;
    api(&app,"POST",accept,&c,Some(json!({"token":invite_c["token"]})),StatusCode::OK).await;
    let listed=api(&app,"GET",&members,&a,None,StatusCode::OK).await;assert_eq!(listed["items"].as_array().unwrap().len(),3);
    let target_a=format!("{members}/{}",alice["id"].as_str().unwrap());
    api(&app,"DELETE",&target_a,&b,Some(json!({"expectedVersion":4})),StatusCode::FORBIDDEN).await;
    let target_c=format!("{members}/{}",charlie["id"].as_str().unwrap());
    api(&app,"PATCH",&target_c,&a,Some(json!({"expectedVersion":4,"role":"admin"})),StatusCode::OK).await;
    api(&app,"DELETE",&target_c,&b,Some(json!({"expectedVersion":5})),StatusCode::FORBIDDEN).await;
    api(&app,"POST",&format!("{path}/transfer-ownership"),&a,Some(json!({"expectedVersion":5,"userId":bob["id"]})),StatusCode::OK).await;
    api(&app,"DELETE",&target_c,&b,Some(json!({"expectedVersion":6})),StatusCode::NO_CONTENT).await;
    api(&app,"GET",&path,&c,None,StatusCode::NOT_FOUND).await;
    api(&app,"DELETE",&path,&a,Some(json!({"expectedVersion":7})),StatusCode::FORBIDDEN).await;
    api(&app,"DELETE",&path,&b,Some(json!({"expectedVersion":7})),StatusCode::NO_CONTENT).await;
    // Positive verified-email acceptance using a new team, then disable the user with migrator authority.
    let team=api(&app,"POST",teams,&a,Some(json!({"name":"Email invitation"})),StatusCode::CREATED).await;
    let path=format!("{teams}/{}",team["id"].as_str().unwrap());
    let inv=api(&app,"POST",&format!("{path}/invitations"),&a,Some(json!({"email":"same@example.invalid","role":"member"})),StatusCode::CREATED).await;
    api(&app,"POST",accept,&b,Some(json!({"token":inv["token"]})),StatusCode::OK).await;
    let mut migrator=PgConnection::connect(&std::env::var("NOTES_MIGRATION_DATABASE_URL").unwrap()).await.unwrap();
    let bob_path=format!("{path}/members/{}",bob["id"].as_str().unwrap());
    api(&app,"PATCH",&bob_path,&a,Some(json!({"expectedVersion":2,"role":"admin"})),StatusCode::OK).await;
    let delegated=api(&app,"POST",&format!("{path}/invitations"),&b,Some(json!({"targetUserId":charlie["id"],"role":"member"})),StatusCode::CREATED).await;
    api(&app,"PATCH",&bob_path,&a,Some(json!({"expectedVersion":3,"role":"member"})),StatusCode::OK).await;
    api(&app,"POST",accept,&c,Some(json!({"token":delegated["token"]})),StatusCode::NOT_FOUND).await;
    api(&app,"PATCH",&bob_path,&a,Some(json!({"expectedVersion":4,"role":"admin"})),StatusCode::OK).await;
    api(&app,"POST",accept,&c,Some(json!({"token":delegated["token"]})),StatusCode::NOT_FOUND).await;
    let expired=api(&app,"POST",&format!("{path}/invitations"),&a,Some(json!({"targetUserId":charlie["id"],"role":"member"})),StatusCode::CREATED).await;
    sqlx::query("UPDATE public.team_invitations SET created_at=now()-interval '2 days',expires_at=now()-interval '1 day' WHERE id=$1").bind(uuid::Uuid::parse_str(expired["id"].as_str().unwrap()).unwrap()).execute(&mut migrator).await.unwrap();
    api(&app,"POST",accept,&c,Some(json!({"token":expired["token"]})),StatusCode::NOT_FOUND).await;
    sqlx::query("UPDATE public.users SET enabled=false WHERE id=$1").bind(uuid::Uuid::parse_str(bob["id"].as_str().unwrap()).unwrap()).execute(&mut migrator).await.unwrap();
    api(&app,"GET",me,&b,None,StatusCode::FORBIDDEN).await;
    api(&app,"GET","/api/v1/identity",&b,None,StatusCode::FORBIDDEN).await;
    api(&app,"DELETE",&path,&a,Some(json!({"expectedVersion":5})),StatusCode::NO_CONTENT).await;
    task.abort();pool.close().await;
}

#[tokio::test]
async fn all_application_routes_require_an_authenticated_actor() {
    let app=router_with_services(None,None);
    let id="00000000-0000-0000-0000-000000000001";
    for (method,path) in [
        ("GET","/api/v1/users/me".into()),("PATCH","/api/v1/users/me".into()),
        ("GET","/api/v1/users/directory".into()),("GET","/api/v1/teams".into()),("POST","/api/v1/teams".into()),
        ("GET",format!("/api/v1/teams/{id}")),("PATCH",format!("/api/v1/teams/{id}")),("DELETE",format!("/api/v1/teams/{id}")),
        ("GET",format!("/api/v1/teams/{id}/members")),("PATCH",format!("/api/v1/teams/{id}/members/{id}")),("DELETE",format!("/api/v1/teams/{id}/members/{id}")),
        ("POST",format!("/api/v1/teams/{id}/transfer-ownership")),("GET",format!("/api/v1/teams/{id}/invitations")),("POST",format!("/api/v1/teams/{id}/invitations")),
        ("DELETE",format!("/api/v1/teams/{id}/invitations/{id}")),("POST","/api/v1/team-invitations/accept".into()),
    ] {
        let response=app.clone().oneshot(Request::builder().method(method).uri(path.as_str()).header("x-forwarded-user","forged").body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(response.status(),StatusCode::UNAUTHORIZED,"{method} {path}");
    }
}
