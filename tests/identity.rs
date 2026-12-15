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
    assert_ne!(alice["id"],bob["id"]); assert!(alice["verifiedEmail"].is_null()); assert!(bob["verifiedEmail"].is_null()); assert!(charlie["verifiedEmail"].is_null());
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
    api(&app,"POST",&invites,&b,Some(json!({"email":"same@example.invalid","role":"member"})),StatusCode::BAD_REQUEST).await;
    let email_inv=api(&app,"POST",&invites,&b,Some(json!({"targetUserId":charlie["id"],"role":"member"})),StatusCode::CREATED).await;
    api(&app,"POST",accept,&a,Some(json!({"token":email_inv["token"]})),StatusCode::NOT_FOUND).await;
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
    // UUID-targeted acceptance, then disable the user with migrator authority.
    let team=api(&app,"POST",teams,&a,Some(json!({"name":"UUID invitation"})),StatusCode::CREATED).await;
    let path=format!("{teams}/{}",team["id"].as_str().unwrap());
    api(&app,"POST",&format!("{path}/invitations"),&a,Some(json!({"email":"same@example.invalid","role":"member"})),StatusCode::BAD_REQUEST).await;
    let inv=api(&app,"POST",&format!("{path}/invitations"),&a,Some(json!({"targetUserId":bob["id"],"role":"member"})),StatusCode::CREATED).await;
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
        ("GET","/api/v1/search?q=x".into()),("HEAD","/api/v1/search?q=x".into()),
        ("GET","/api/v1/notes".into()),("POST","/api/v1/notes".into()),
        ("GET",format!("/api/v1/notes/{id}")),("PATCH",format!("/api/v1/notes/{id}")),("DELETE",format!("/api/v1/notes/{id}")),
        ("POST",format!("/api/v1/notes/{id}/move")),("POST",format!("/api/v1/notes/{id}/restore")),
        ("GET",format!("/api/v1/notes/{id}/revisions")),("GET",format!("/api/v1/notes/{id}/revisions/compare")),("GET",format!("/api/v1/notes/{id}/revisions/1")),("POST",format!("/api/v1/notes/{id}/revisions/1/restore")),
        ("GET","/api/v1/collections".into()),("POST","/api/v1/collections".into()),
        ("GET",format!("/api/v1/collections/{id}")),("PATCH",format!("/api/v1/collections/{id}")),("DELETE",format!("/api/v1/collections/{id}")),
        ("GET",format!("/api/v1/collections/{id}/children")),("GET",format!("/api/v1/collections/{id}/notes")),
        ("POST",format!("/api/v1/collections/{id}/move")),("POST",format!("/api/v1/collections/{id}/archive")),("POST",format!("/api/v1/collections/{id}/unarchive")),("POST",format!("/api/v1/collections/{id}/restore")),
        ("GET",format!("/api/v1/notes/{id}/shares")),("POST",format!("/api/v1/notes/{id}/shares")),
        ("GET",format!("/api/v1/collections/{id}/shares")),("POST",format!("/api/v1/collections/{id}/shares")),
        ("GET",format!("/api/v1/shares/{id}")),("PATCH",format!("/api/v1/shares/{id}")),("DELETE",format!("/api/v1/shares/{id}")),
        ("GET",format!("/api/v1/shares/{id}/recipients")),("POST",format!("/api/v1/shares/{id}/recipients")),
        ("PATCH",format!("/api/v1/shares/{id}/recipients/{id}")),("DELETE",format!("/api/v1/shares/{id}/recipients/{id}")),
        ("DELETE",format!("/api/v1/shares/{id}/grants/{id}/leave")),("GET",format!("/api/v1/shares/{id}/history")),
        ("GET","/api/v1/shared-with-me".into()),("GET","/api/v1/shared-by-me".into()),
        ("GET","/api/v1/tags".into()),("POST","/api/v1/tags".into()),
        ("PATCH",format!("/api/v1/tags/{id}")),("DELETE",format!("/api/v1/tags/{id}")),
        ("GET",format!("/api/v1/notes/{id}/tags")),("POST",format!("/api/v1/notes/{id}/tags")),("DELETE",format!("/api/v1/notes/{id}/tags/{id}")),
        ("PUT",format!("/api/v1/notes/{id}/favorite")),("DELETE",format!("/api/v1/notes/{id}/favorite")),
        ("PUT",format!("/api/v1/notes/{id}/pin")),("DELETE",format!("/api/v1/notes/{id}/pin")),
        ("PUT",format!("/api/v1/collections/{id}/favorite")),("DELETE",format!("/api/v1/collections/{id}/favorite")),
        ("PUT",format!("/api/v1/collections/{id}/pin")),("DELETE",format!("/api/v1/collections/{id}/pin")),
        ("GET","/api/v1/favorites".into()),("GET","/api/v1/pins".into()),
        ("POST",format!("/api/v1/notes/{id}/archive")),("POST",format!("/api/v1/notes/{id}/unarchive")),
        ("POST",format!("/api/v1/notes/{id}/duplicate")),("POST",format!("/api/v1/collections/{id}/duplicate")),
        ("GET","/api/v1/trash".into()),("DELETE",format!("/api/v1/trash/{id}")),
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

#[tokio::test]
#[ignore = "requires disposable migrated PostgreSQL; synthetic OIDC, not real Rauthy"]
async fn collection_hierarchy_sharing_and_atomic_lifecycle() {
    use notes_service::database::{runtime_pool,schema_ready};
    use sqlx::{Connection,PgConnection};
    use uuid::Uuid;
    assert_eq!(std::env::var("NOTES_TEST_FRESH_DATABASE").as_deref(),Ok("1"));
    let pool=runtime_pool().unwrap().unwrap(); assert!(schema_ready(&pool).await);
    let (mock,provider,task)=mock().await; let app=router_with_services(Some(pool.clone()),Some(provider));
    let token=|sub:&str| { let mut c=claims(&mock.issuer);c["sub"]=json!(sub);signed(&c,"one","at+jwt",TEST_PRIVATE_1) };
    let a=token("collection-alice");let b=token("collection-bob");let c=token("collection-charlie");let d=token("collection-david");
    let mut users=Vec::new();
    for t in [&a,&b,&c,&d] {let v=api(&app,"GET","/api/v1/users/me",t,None,StatusCode::OK).await;users.push(Uuid::parse_str(v["id"].as_str().unwrap()).unwrap());}
    let [alice,bob,charlie,david]:[Uuid;4]=users.try_into().unwrap();
    let base="/api/v1/collections";
    let root=api(&app,"POST",base,&a,Some(json!({"name":"Shared"})),StatusCode::CREATED).await;
    let other=api(&app,"POST",base,&a,Some(json!({"name":"Other"})),StatusCode::CREATED).await;
    let private=api(&app,"POST",base,&a,Some(json!({"name":"Private"})),StatusCode::CREATED).await;
    let nested=api(&app,"POST",base,&a,Some(json!({"name":"Nested","parentId":root["id"]})),StatusCode::CREATED).await;
    let old=api(&app,"POST",base,&a,Some(json!({"name":"Previously trashed","parentId":nested["id"]})),StatusCode::CREATED).await;
    let hidden=api(&app,"POST",base,&a,Some(json!({"name":"Direct share","parentId":private["id"]})),StatusCode::CREATED).await;
    let id=|v:&Value|Uuid::parse_str(v["id"].as_str().unwrap()).unwrap();
    let rid=id(&root);let oid=id(&other);let nid=id(&nested);let hid=id(&hidden);let note=Uuid::new_v4();
    let p=format!("{base}/{nid}");let mp=format!("{p}/move");let rp=format!("{base}/{rid}");
    api(&app,"GET",&p,&b,None,StatusCode::NOT_FOUND).await;
    api(&app,"PATCH",&p,&a,Some(json!({"expectedVersion":1,"name":"Renamed"})),StatusCode::OK).await;
    api(&app,"PATCH",&p,&a,Some(json!({"expectedVersion":1,"name":"Stale"})),StatusCode::CONFLICT).await;
    api(&app,"POST",&format!("{rp}/move"),&a,Some(json!({"expectedVersion":1,"parentId":nid})),StatusCode::UNPROCESSABLE_ENTITY).await;
    api(&app,"POST",&mp,&a,Some(json!({"expectedVersion":2})),StatusCode::BAD_REQUEST).await;
    let foreign=api(&app,"POST",base,&b,Some(json!({"name":"Bob root"})),StatusCode::CREATED).await;
    api(&app,"POST",&mp,&a,Some(json!({"expectedVersion":2,"parentId":foreign["id"]})),StatusCode::NOT_FOUND).await;
    // Seed shares as migrator until NOTE-09 supplies their public mutation routes.
    let mut admin=PgConnection::connect(&std::env::var("NOTES_MIGRATION_DATABASE_URL").unwrap()).await.unwrap();
    let mut tx=admin.begin().await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock($1)").bind(0x4e4f_5445_535f_4150_i64).execute(&mut *tx).await.unwrap();
    sqlx::query("INSERT INTO public.resources(id,kind,owner_id,created_by,parent_collection_id) VALUES($1,'note',$2,$2,$3)").bind(note).bind(alice).bind(nid).execute(&mut *tx).await.unwrap();
    sqlx::query("INSERT INTO public.notes(resource_id,title,content_format,content) VALUES($1,'Fixture','plain_text','{\"text\":\"not in summaries\"}')").bind(note).execute(&mut *tx).await.unwrap();
    sqlx::query("INSERT INTO public.note_revisions(note_id,version,title,content_format,content,content_schema_version,author_id) SELECT resource_id,1,title,content_format,content,1,$2 FROM public.notes WHERE resource_id=$1").bind(note).bind(alice).execute(&mut *tx).await.unwrap();
    let root_grant=Uuid::new_v4();let delegated=Uuid::new_v4();
    for (scope,grantor,recipient,perm,edge,source) in [(rid,alice,bob,1023,root_grant,None),(nid,bob,charlie,1,delegated,Some(root_grant)),(oid,alice,bob,1023,Uuid::new_v4(),None),(oid,alice,david,1,Uuid::new_v4(),None),(hid,alice,charlie,1,Uuid::new_v4(),None),(id(&foreign),bob,alice,1023,Uuid::new_v4(),None)] {
        let owner=if scope==id(&foreign){bob}else{alice};
        let share:Uuid=sqlx::query_scalar("INSERT INTO public.shares(resource_id,owner_id,resource_kind,grantor_id) VALUES($1,$2,'collection',$3) RETURNING id").bind(scope).bind(owner).bind(grantor).fetch_one(&mut *tx).await.unwrap();
        sqlx::query("INSERT INTO public.share_recipients(id,share_id,grantor_id,owner_id,resource_kind,recipient_id,permissions,source_grant_id) VALUES($1,$2,$3,$4,'collection',$5,$6,$7)").bind(edge).bind(share).bind(grantor).bind(owner).bind(recipient).bind(perm).bind(source).execute(&mut *tx).await.unwrap();
    }
    tx.commit().await.unwrap();
    api(&app,"POST",&mp,&a,Some(json!({"expectedVersion":2,"parentId":foreign["id"],"confirmExposure":true})),StatusCode::UNPROCESSABLE_ENTITY).await;
    let redacted=api(&app,"GET",&format!("{base}/{hid}"),&c,None,StatusCode::OK).await;assert!(redacted["parentId"].is_null());
    let list=api(&app,"GET",base,&c,None,StatusCode::OK).await;assert!(list["items"].as_array().unwrap().iter().any(|x|x["id"]==hidden["id"]));
    let notes=api(&app,"GET",&format!("{p}/notes"),&c,None,StatusCode::OK).await;
    assert_eq!(notes["items"][0]["title"],"Fixture");assert!(notes["items"][0].get("content").is_none());
    api(&app,"POST",base,&c,Some(json!({"name":"Denied","parentId":nid,"acceptInheritedAccess":true})),StatusCode::FORBIDDEN).await;
    api(&app,"POST",base,&b,Some(json!({"name":"Created by Bob","parentId":rid})),StatusCode::PRECONDITION_FAILED).await;
    let made=api(&app,"POST",base,&b,Some(json!({"name":"Created by Bob","parentId":rid,"acceptInheritedAccess":true})),StatusCode::CREATED).await;
    assert_eq!(made["ownerId"],json!(alice));assert_eq!(made["createdBy"],json!(bob));
    api(&app,"POST",&mp,&b,Some(json!({"expectedVersion":2,"parentId":oid,"confirmExposure":true})),StatusCode::FORBIDDEN).await;
    api(&app,"POST",&mp,&a,Some(json!({"expectedVersion":2,"parentId":oid})),StatusCode::PRECONDITION_FAILED).await;
    api(&app,"POST",&mp,&a,Some(json!({"expectedVersion":2,"parentId":oid,"confirmExposure":true})),StatusCode::OK).await;
    api(&app,"GET",&p,&c,None,StatusCode::NOT_FOUND).await;
    api(&app,"GET",&p,&d,None,StatusCode::OK).await;
    api(&app,"POST",&mp,&a,Some(json!({"expectedVersion":3,"parentId":rid,"confirmExposure":true})),StatusCode::OK).await;
    api(&app,"GET",&p,&c,None,StatusCode::NOT_FOUND).await;
    let revoked:bool=sqlx::query_scalar("SELECT revoked_at IS NOT NULL FROM public.share_recipients WHERE id=$1").bind(delegated).fetch_one(&mut admin).await.unwrap();assert!(revoked);
    api(&app,"POST",&format!("{p}/archive"),&b,Some(json!({"expectedVersion":4})),StatusCode::OK).await;
    assert_eq!(api(&app,"GET",&format!("{p}/notes"),&b,None,StatusCode::OK).await["items"],json!([]));
    assert_eq!(api(&app,"GET",&format!("{p}/notes?archived=true"),&b,None,StatusCode::OK).await["items"][0]["effectivelyArchived"],true);
    api(&app,"POST",&format!("{p}/unarchive"),&a,Some(json!({"expectedVersion":5})),StatusCode::OK).await;
    let old_path=format!("{base}/{}",id(&old));
    api(&app,"DELETE",&format!("{old_path}?expectedVersion=1"),&a,None,StatusCode::NO_CONTENT).await;
    api(&app,"DELETE",&format!("{p}?expectedVersion=6"),&b,None,StatusCode::NO_CONTENT).await;
    api(&app,"GET",&p,&a,None,StatusCode::NOT_FOUND).await;
    api(&app,"POST",&format!("{p}/restore"),&b,Some(json!({"expectedVersion":7,"confirmExposure":true})),StatusCode::NOT_FOUND).await;
    api(&app,"POST",&format!("{p}/restore"),&a,Some(json!({"expectedVersion":7})),StatusCode::PRECONDITION_FAILED).await;
    api(&app,"POST",&format!("{p}/restore"),&a,Some(json!({"expectedVersion":7,"confirmExposure":true})),StatusCode::OK).await;
    api(&app,"GET",&old_path,&a,None,StatusCode::NOT_FOUND).await;
    api(&app,"GET",&p,&c,None,StatusCode::NOT_FOUND).await;
    let versions:Vec<i64>=sqlx::query_scalar("SELECT version FROM public.note_revisions WHERE note_id=$1 ORDER BY version").bind(note).fetch_all(&mut admin).await.unwrap();assert_eq!(versions,vec![1,2,3]);
    // Serial lock prevents a concurrent pair of moves forming a cycle.
    let one=api(&app,"POST",base,&a,Some(json!({"name":"one"})),StatusCode::CREATED).await;
    let two=api(&app,"POST",base,&a,Some(json!({"name":"two"})),StatusCode::CREATED).await;
    let req=|from:Uuid,to:Uuid| Request::builder().method("POST").uri(format!("{base}/{from}/move")).header("authorization",format!("Bearer {a}")).header("content-type","application/json").body(Body::from(json!({"expectedVersion":1,"parentId":to}).to_string())).unwrap();
    let (x,y)=tokio::join!(app.clone().oneshot(req(id(&one),id(&two))),app.clone().oneshot(req(id(&two),id(&one))));
    let statuses=[x.unwrap().status(),y.unwrap().status()];assert!(statuses.contains(&StatusCode::OK));assert!(statuses.contains(&StatusCode::UNPROCESSABLE_ENTITY));
    // A valid direct grant survives ordinary trash as dormant, and can only
    // become visible again after the owner confirms restoration exposure.
    let dormant=api(&app,"POST",base,&a,Some(json!({"name":"Dormant grant"})),StatusCode::CREATED).await;
    let dormant_id=id(&dormant);let dormant_path=format!("{base}/{dormant_id}");
    let mut fixture=admin.begin().await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock($1)").bind(0x4e4f_5445_535f_4150_i64).execute(&mut *fixture).await.unwrap();
    let direct_share:Uuid=sqlx::query_scalar("INSERT INTO public.shares(resource_id,owner_id,resource_kind,grantor_id) VALUES($1,$2,'collection',$2) RETURNING id").bind(dormant_id).bind(alice).fetch_one(&mut *fixture).await.unwrap();
    sqlx::query("INSERT INTO public.share_recipients(share_id,grantor_id,owner_id,resource_kind,recipient_id,permissions) VALUES($1,$2,$2,'collection',$3,1)").bind(direct_share).bind(alice).bind(david).execute(&mut *fixture).await.unwrap();
    fixture.commit().await.unwrap();
    api(&app,"GET",&dormant_path,&d,None,StatusCode::OK).await;
    api(&app,"DELETE",&format!("{dormant_path}?expectedVersion=1"),&a,None,StatusCode::NO_CONTENT).await;
    api(&app,"GET",&dormant_path,&d,None,StatusCode::NOT_FOUND).await;
    api(&app,"POST",&format!("{dormant_path}/restore"),&a,Some(json!({"expectedVersion":2})),StatusCode::PRECONDITION_FAILED).await;
    api(&app,"GET",&dormant_path,&d,None,StatusCode::NOT_FOUND).await;
    api(&app,"POST",&format!("{dormant_path}/restore"),&a,Some(json!({"expectedVersion":2,"confirmExposure":true})),StatusCode::OK).await;
    api(&app,"GET",&dormant_path,&d,None,StatusCode::OK).await;
    let first=api(&app,"GET",&format!("{base}?limit=1"),&a,None,StatusCode::OK).await;
    assert_eq!(first["items"].as_array().unwrap().len(),1);
    let second=api(&app,"GET",&format!("{base}?limit=1&after={}",first["nextAfter"].as_str().unwrap()),&a,None,StatusCode::OK).await;
    assert_ne!(first["items"][0]["id"],second["items"][0]["id"]);
    // Exact collection depth bound, including descendants of a moved subtree.
    let mut parent=None;
    for level in 1..=32 {let v=api(&app,"POST",base,&a,Some(json!({"name":format!("depth-{level}"),"parentId":parent})),StatusCode::CREATED).await;parent=Some(id(&v));}
    api(&app,"POST",base,&a,Some(json!({"name":"Too deep","parentId":parent})),StatusCode::UNPROCESSABLE_ENTITY).await;
    let shallow=api(&app,"POST",base,&a,Some(json!({"name":"Move subtree"})),StatusCode::CREATED).await;
    api(&app,"POST",base,&a,Some(json!({"name":"Move child","parentId":shallow["id"]})),StatusCode::CREATED).await;
    api(&app,"POST",&format!("{base}/{}/move",id(&shallow)),&a,Some(json!({"expectedVersion":1,"parentId":parent})),StatusCode::UNPROCESSABLE_ENTITY).await;
    task.abort(); pool.close().await;
}

#[tokio::test]
#[ignore = "requires disposable migrated PostgreSQL; synthetic OIDC, not real Rauthy"]
async fn note_formats_crud_permissions_and_atomic_snapshots() {
    use notes_service::database::{runtime_pool,schema_ready};
    use sqlx::{Connection,PgConnection};
    use uuid::Uuid;
    assert_eq!(std::env::var("NOTES_TEST_FRESH_DATABASE").as_deref(),Ok("1"));
    let pool=runtime_pool().unwrap().unwrap();assert!(schema_ready(&pool).await);
    let (mock,provider,task)=mock().await;let app=router_with_services(Some(pool.clone()),Some(provider));
    let token=|sub:&str|{let mut c=claims(&mock.issuer);c["sub"]=json!(sub);signed(&c,"one","at+jwt",TEST_PRIVATE_1)};
    let a=token("notes-alice");let b=token("notes-bob");let c=token("notes-charlie");
    let id=|v:&Value|Uuid::parse_str(v["id"].as_str().unwrap()).unwrap();
    let alice=id(&api(&app,"GET","/api/v1/users/me",&a,None,StatusCode::OK).await);
    let bob=id(&api(&app,"GET","/api/v1/users/me",&b,None,StatusCode::OK).await);
    let charlie=id(&api(&app,"GET","/api/v1/users/me",&c,None,StatusCode::OK).await);
    let shared=id(&api(&app,"POST","/api/v1/collections",&a,Some(json!({"name":"Shared"})),StatusCode::CREATED).await);
    let private=id(&api(&app,"POST","/api/v1/collections",&a,Some(json!({"name":"Private"})),StatusCode::CREATED).await);
    let foreign=id(&api(&app,"POST","/api/v1/collections",&b,Some(json!({"name":"Foreign"})),StatusCode::CREATED).await);
    let base="/api/v1/notes";
    let plain=json!({"text":"  世界\r\n\n end  "});
    let md=json!({"text":"# Planning\n\n- [x] task\n\n| A | B |\n| --- | --- |\n| x | y |\n\n`code`"});
    let rich=json!({"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"é文","marks":[{"type":"bold"}]}]}]});
    let make=|format:&str,content:Value,parent:Option<Uuid>|json!({"title":"Test","contentFormat":format,"contentSchemaVersion":1,"content":content,"collectionId":parent});
    let mut ids=Vec::new();
    for (format,content,parent) in [("plain_text",plain.clone(),None),("markdown",md.clone(),Some(private)),("rich_text",rich.clone(),Some(private))] {
        let v=api(&app,"POST",base,&a,Some(make(format,content.clone(),parent)),StatusCode::CREATED).await;
        let target=id(&v);ids.push(target);assert_eq!(v["version"],1);assert_eq!(v["content"],content);assert_eq!(v["parentId"],json!(parent));
        let p=format!("{base}/{target}");assert_eq!(api(&app,"GET",&p,&a,None,StatusCode::OK).await["content"],content);
        api(&app,"GET",&p,&b,None,StatusCode::NOT_FOUND).await;
        api(&app,"PATCH",&p,&b,Some(json!({"expectedVersion":1,"title":"Bad"})),StatusCode::NOT_FOUND).await;
        api(&app,"DELETE",&format!("{p}?expectedVersion=1"),&b,None,StatusCode::NOT_FOUND).await;
    }
    let target=ids[0];let path=format!("{base}/{target}");
    assert_eq!(api(&app,"GET",base,&b,None,StatusCode::OK).await["items"],json!([]));
    let page=api(&app,"GET",&format!("{base}?rootOnly=true"),&a,None,StatusCode::OK).await;
    assert_eq!(page["items"].as_array().unwrap().len(),1);assert!(page["items"][0].get("content").is_none());
    let page=api(&app,"GET",&format!("{base}?collectionId={private}"),&a,None,StatusCode::OK).await;
    assert_eq!(page["items"].as_array().unwrap().len(),2);
    for (format,content) in [("html",plain.clone()),("plain_text",json!({"text":"x","extra":true})),("markdown",json!({"text":"[bad](javascript:evil)"})),("rich_text",json!({"type":"doc","content":[{"type":"attachment","attrs":{"id":target}}]}))] {
        api(&app,"POST",base,&a,Some(make(format,content,None)),StatusCode::UNPROCESSABLE_ENTITY).await;
    }
    api(&app,"POST",base,&a,Some(make("plain_text",plain.clone(),Some(foreign))),StatusCode::NOT_FOUND).await;
    api(&app,"PATCH",&path,&a,Some(json!({"expectedVersion":1,"content":plain})),StatusCode::BAD_REQUEST).await;
    api(&app,"PATCH",&path,&a,Some(json!({"expectedVersion":1,"title":null})),StatusCode::BAD_REQUEST).await;
    api(&app,"PATCH",&path,&a,Some(json!({"expectedVersion":1,"contentFormat":"markdown","contentSchemaVersion":1,"content":md})),StatusCode::OK).await;
    api(&app,"PATCH",&path,&a,Some(json!({"expectedVersion":1,"title":"stale"})),StatusCode::CONFLICT).await;
    let req=|title:&str|Request::builder().method("PATCH").uri(path.as_str()).header("authorization",format!("Bearer {a}")).header("content-type","application/json").body(Body::from(json!({"expectedVersion":2,"title":title}).to_string())).unwrap();
    let (x,y)=tokio::join!(app.clone().oneshot(req("first")),app.clone().oneshot(req("second")));
    let statuses=[x.unwrap().status(),y.unwrap().status()];assert!(statuses.contains(&StatusCode::OK)&&statuses.contains(&StatusCode::CONFLICT));
    let mut admin=PgConnection::connect(&std::env::var("NOTES_MIGRATION_DATABASE_URL").unwrap()).await.unwrap();
    // Privileged fixture only: NOTE-09 will provide the public sharing mutation API.
    let mut tx=admin.begin().await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock($1)").bind(0x4e4f_5445_535f_4150_i64).execute(&mut *tx).await.unwrap();
    for (scope,kind,recipient,perm) in [(target,"note",bob,3),(shared,"collection",charlie,129),(foreign,"collection",alice,1023)] {
        let owner=if scope==foreign {bob}else{alice};
        let share:Uuid=sqlx::query_scalar("INSERT INTO public.shares(resource_id,owner_id,resource_kind,grantor_id) VALUES($1,$2,$3,$2) RETURNING id").bind(scope).bind(owner).bind(kind).fetch_one(&mut *tx).await.unwrap();
        sqlx::query("INSERT INTO public.share_recipients(share_id,grantor_id,owner_id,resource_kind,recipient_id,permissions) VALUES($1,$2,$2,$3,$4,$5)").bind(share).bind(owner).bind(kind).bind(recipient).bind(perm).execute(&mut *tx).await.unwrap();
    }
    tx.commit().await.unwrap();
    api(&app,"GET",&path,&b,None,StatusCode::OK).await;
    api(&app,"DELETE",&format!("{path}?expectedVersion=3"),&b,None,StatusCode::FORBIDDEN).await;
    api(&app,"PATCH",&path,&b,Some(json!({"expectedVersion":3,"title":"Bob edit"})),StatusCode::OK).await;
    api(&app,"POST",&format!("{path}/move"),&b,Some(json!({"expectedVersion":4,"collectionId":shared,"confirmExposure":true})),StatusCode::FORBIDDEN).await;
    api(&app,"POST",&format!("{path}/move"),&a,Some(json!({"expectedVersion":4,"collectionId":foreign,"confirmExposure":true})),StatusCode::UNPROCESSABLE_ENTITY).await;
    api(&app,"POST",&format!("{path}/move"),&a,Some(json!({"expectedVersion":4,"collectionId":shared})),StatusCode::PRECONDITION_FAILED).await;
    api(&app,"POST",&format!("{path}/move"),&a,Some(json!({"expectedVersion":4,"collectionId":shared,"confirmExposure":true})),StatusCode::OK).await;
    api(&app,"GET",&path,&c,None,StatusCode::OK).await;
    api(&app,"PATCH",&path,&c,Some(json!({"expectedVersion":5,"title":"No edit"})),StatusCode::FORBIDDEN).await;
    api(&app,"POST",base,&c,Some(make("plain_text",plain.clone(),Some(shared))),StatusCode::PRECONDITION_FAILED).await;
    let mut child=make("plain_text",plain.clone(),Some(shared));child["acceptInheritedAccess"]=json!(true);
    let v=api(&app,"POST",base,&c,Some(child),StatusCode::CREATED).await;assert_eq!(v["ownerId"],json!(alice));assert_eq!(v["createdBy"],json!(charlie));
    api(&app,"DELETE",&format!("{path}?expectedVersion=5"),&a,None,StatusCode::NO_CONTENT).await;
    api(&app,"GET",&path,&b,None,StatusCode::NOT_FOUND).await;
    api(&app,"POST",&format!("{path}/restore"),&a,Some(json!({"expectedVersion":6})),StatusCode::PRECONDITION_FAILED).await;
    api(&app,"POST",&format!("{path}/restore"),&a,Some(json!({"expectedVersion":6,"confirmExposure":true})),StatusCode::OK).await;
    let revisions:Vec<i64>=sqlx::query_scalar("SELECT version FROM public.note_revisions WHERE note_id=$1 ORDER BY version").bind(target).fetch_all(&mut admin).await.unwrap();assert_eq!(revisions,vec![1,2,3,4,5,6,7]);
    let original:Value=sqlx::query_scalar("SELECT content FROM public.note_revisions WHERE note_id=$1 AND version=1").bind(target).fetch_one(&mut admin).await.unwrap();assert_eq!(original,plain);
    let search:String=sqlx::query_scalar("SELECT search_text FROM public.notes WHERE resource_id=$1").bind(target).fetch_one(&mut admin).await.unwrap();assert!(search.contains("Planning")&&search.contains("task"));
    task.abort();pool.close().await;
}

#[tokio::test]
#[ignore = "requires disposable migrated PostgreSQL; synthetic OIDC, not real Rauthy"]
async fn revision_history_restore_and_shared_writer_race() {
    use notes_service::database::{runtime_pool,schema_ready};
    use sqlx::{Connection,PgConnection};
    use uuid::Uuid;
    assert_eq!(std::env::var("NOTES_TEST_FRESH_DATABASE").as_deref(),Ok("1"));
    let pool=runtime_pool().unwrap().unwrap();assert!(schema_ready(&pool).await);
    let (mock,provider,task)=mock().await;let app=router_with_services(Some(pool.clone()),Some(provider));
    let token=|sub:&str|{let mut c=claims(&mock.issuer);c["sub"]=json!(sub);signed(&c,"one","at+jwt",TEST_PRIVATE_1)};
    let a=token("revision-alice");let b=token("revision-bob");let c=token("revision-charlie");let d=token("revision-david");
    let id=|v:&Value|Uuid::parse_str(v["id"].as_str().unwrap()).unwrap();
    let mut users=Vec::new();for t in [&a,&b,&c,&d] {users.push(id(&api(&app,"GET","/api/v1/users/me",t,None,StatusCode::OK).await));}
    let [alice,bob,charlie,david]:[Uuid;4]=users.try_into().unwrap();
    let collection=id(&api(&app,"POST","/api/v1/collections",&a,Some(json!({"name":"Revision folder"})),StatusCode::CREATED).await);
    let original=json!({"text":"# Original\n\n- task"});
    let note=id(&api(&app,"POST","/api/v1/notes",&a,Some(json!({"title":"Original","contentFormat":"markdown","contentSchemaVersion":1,"content":original,"collectionId":collection})),StatusCode::CREATED).await);
    let path=format!("/api/v1/notes/{note}");let hist=format!("{path}/revisions");let restore=format!("{hist}/1/restore");
    api(&app,"PATCH",&path,&a,Some(json!({"expectedVersion":1,"title":"Second","contentFormat":"plain_text","contentSchemaVersion":1,"content":{"text":"replacement"}})),StatusCode::OK).await;
    let mut admin=PgConnection::connect(&std::env::var("NOTES_MIGRATION_DATABASE_URL").unwrap()).await.unwrap();
    let mut tx=admin.begin().await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock($1)").bind(0x4e4f_5445_535f_4150_i64).execute(&mut *tx).await.unwrap();
    let share:Uuid=sqlx::query_scalar("INSERT INTO public.shares(resource_id,owner_id,resource_kind,grantor_id) VALUES($1,$2,'note',$2) RETURNING id").bind(note).bind(alice).fetch_one(&mut *tx).await.unwrap();
    for (recipient,perm) in [(bob,3),(charlie,5),(david,7)] {
        sqlx::query("INSERT INTO public.share_recipients(share_id,grantor_id,owner_id,resource_kind,recipient_id,permissions) VALUES($1,$2,$2,'note',$3,$4)").bind(share).bind(alice).bind(recipient).bind(perm).execute(&mut *tx).await.unwrap();
    }
    tx.commit().await.unwrap();
    let compare=format!("{hist}/compare?fromVersion=1&toVersion=2");
    for uri in [&hist,&format!("{hist}/1"),&compare] {api(&app,"GET",uri,&b,None,StatusCode::FORBIDDEN).await;}
    api(&app,"POST",&restore,&b,Some(json!({"expectedVersion":2})),StatusCode::FORBIDDEN).await;
    api(&app,"POST",&restore,&c,Some(json!({"expectedVersion":2})),StatusCode::FORBIDDEN).await;
    let page=api(&app,"GET",&format!("{hist}?limit=1"),&c,None,StatusCode::OK).await;
    assert_eq!(page["currentVersion"],2);assert_eq!(page["nextAfter"],1);assert!(page["items"][0].get("content").is_none());
    let next=api(&app,"GET",&format!("{hist}?after=1&limit=1"),&c,None,StatusCode::OK).await;
    assert_eq!(next["items"][0]["version"],2);assert!(next["nextAfter"].is_null());
    let diff=api(&app,"GET",&compare,&c,None,StatusCode::OK).await;
    assert_eq!(diff["from"]["content"],original);assert_eq!(diff["changedFields"],json!(["title","contentFormat","content"]));
    assert_eq!(diff["from"]["authorId"],json!(alice));assert!(diff["from"].get("parentId").is_none());
    api(&app,"GET",&format!("{hist}/999"),&c,None,StatusCode::NOT_FOUND).await;
    api(&app,"GET",&format!("{hist}/compare?fromVersion=1&toVersion=999"),&c,None,StatusCode::NOT_FOUND).await;
    api(&app,"GET",&format!("{hist}/0"),&c,None,StatusCode::BAD_REQUEST).await;
    api(&app,"GET",&format!("{hist}?after=0"),&c,None,StatusCode::BAD_REQUEST).await;
    api(&app,"POST",&format!("{hist}/2/restore"),&a,Some(json!({"expectedVersion":2})),StatusCode::BAD_REQUEST).await;
    let stale=api(&app,"POST",&restore,&d,Some(json!({"expectedVersion":1})),StatusCode::CONFLICT).await;
    assert_eq!(stale["error"]["expectedVersion"],1);assert_eq!(stale["error"]["currentVersion"],2);
    // Two different authenticated users update the same version; one commits.
    let req=|token:&str,title:&str|Request::builder().method("PATCH").uri(path.as_str()).header("authorization",format!("Bearer {token}")).header("content-type","application/json").body(Body::from(json!({"expectedVersion":2,"title":title}).to_string())).unwrap();
    let (x,y)=tokio::join!(app.clone().oneshot(req(&a,"Alice edit")),app.clone().oneshot(req(&d,"David edit")));
    let mut responses=[x.unwrap(),y.unwrap()];responses.sort_by_key(|r|r.status().as_u16());
    assert_eq!(responses[0].status(),StatusCode::OK);assert_eq!(responses[1].status(),StatusCode::CONFLICT);
    let [_,conflicting]=responses;
    let conflict:Value=serde_json::from_slice(&to_bytes(conflicting.into_body(),65536).await.unwrap()).unwrap();
    assert_eq!(conflict["error"]["currentVersion"],3);assert_eq!(conflict["error"]["expectedVersion"],2);
    let restored=api(&app,"POST",&restore,&d,Some(json!({"expectedVersion":3})),StatusCode::OK).await;
    assert_eq!(restored["version"],4);assert_eq!(restored["title"],"Original");assert_eq!(restored["content"],original);assert_eq!(restored["contentFormat"],"markdown");
    let r4=api(&app,"GET",&format!("{hist}/4"),&a,None,StatusCode::OK).await;
    assert_eq!(r4["restoredFromVersion"],1);assert_eq!(r4["authorId"],json!(david));
    let owner_view=api(&app,"GET",&path,&a,None,StatusCode::OK).await;assert_eq!(owner_view["parentId"],json!(collection));
    // Revocation is committed before subsequent attempts; no version or history leaks.
    let mut tx=admin.begin().await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock($1)").bind(0x4e4f_5445_535f_4150_i64).execute(&mut *tx).await.unwrap();
    sqlx::query("UPDATE public.share_recipients SET revoked_at=now() WHERE share_id=$1 AND recipient_id=$2").bind(share).bind(david).execute(&mut *tx).await.unwrap();
    tx.commit().await.unwrap();
    let denied=api(&app,"PATCH",&path,&d,Some(json!({"expectedVersion":2,"title":"Revoked"})),StatusCode::NOT_FOUND).await;
    assert!(denied["error"].get("currentVersion").is_none());
    api(&app,"GET",&compare,&d,None,StatusCode::NOT_FOUND).await;
    api(&app,"POST",&restore,&d,Some(json!({"expectedVersion":4})),StatusCode::NOT_FOUND).await;
    let restored=api(&app,"POST",&restore,&a,Some(json!({"expectedVersion":4})),StatusCode::OK).await;assert_eq!(restored["version"],5);
    api(&app,"GET",&path,&d,None,StatusCode::NOT_FOUND).await;
    let revisions:Vec<i64>=sqlx::query_scalar("SELECT version FROM public.note_revisions WHERE note_id=$1 ORDER BY version").bind(note).fetch_all(&mut admin).await.unwrap();assert_eq!(revisions,vec![1,2,3,4,5]);
    let search:String=sqlx::query_scalar("SELECT search_text FROM public.notes WHERE resource_id=$1").bind(note).fetch_one(&mut admin).await.unwrap();assert!(search.contains("Original")&&search.contains("task"));
    task.abort();pool.close().await;
}

#[tokio::test]
#[ignore = "requires disposable PostgreSQL migrated through NOTE-09; synthetic OIDC"]
async fn sharing_grantor_control_cascade_and_inheritance() {
    use notes_service::database::{runtime_pool,schema_ready};
    assert_eq!(std::env::var("NOTES_TEST_FRESH_DATABASE").as_deref(),Ok("1"));
    let pool=runtime_pool().unwrap().unwrap();assert!(schema_ready(&pool).await);
    let (mock,provider,task)=mock().await;let app=router_with_services(Some(pool.clone()),Some(provider));
    let token=|sub:&str|{let mut c=claims(&mock.issuer);c["sub"]=json!(sub);signed(&c,"one","at+jwt",TEST_PRIVATE_1)};
    let a=token("share-alice");let b=token("share-bob");let c=token("share-charlie");let d=token("share-david");
    let bob=api(&app,"GET","/api/v1/users/me",&b,None,StatusCode::OK).await["id"].clone();
    let charlie=api(&app,"GET","/api/v1/users/me",&c,None,StatusCode::OK).await["id"].clone();
    let david=api(&app,"GET","/api/v1/users/me",&d,None,StatusCode::OK).await["id"].clone();
    let root=api(&app,"POST","/api/v1/collections",&a,Some(json!({"name":"Share root"})),StatusCode::CREATED).await;
    let root_id=root["id"].as_str().unwrap();let root_path=format!("/api/v1/collections/{root_id}");
    let folder=api(&app,"POST","/api/v1/collections",&a,Some(json!({"name":"Nested","parentId":root_id})),StatusCode::CREATED).await;
    let folder_id=folder["id"].as_str().unwrap();
    let note=api(&app,"POST","/api/v1/notes",&a,Some(json!({"title":"Note","contentFormat":"plain_text","contentSchemaVersion":1,"content":{"text":"shared"},"collectionId":folder_id})),StatusCode::CREATED).await;
    let note_path=format!("/api/v1/notes/{}",note["id"].as_str().unwrap());let note_shares=format!("{note_path}/shares");let root_shares=format!("{root_path}/shares");
    // Initial grant read/edit only: Bob cannot reshare even though he can edit.
    let initial=api(&app,"POST",&root_shares,&a,Some(json!({"recipients":[{"userId":bob,"permissions":{"edit":true}}]})),StatusCode::CREATED).await;
    let share_id=initial["id"].as_str().unwrap();let share_path=format!("/api/v1/shares/{share_id}");let bob_path=format!("{share_path}/recipients/{}",bob.as_str().unwrap());
    let source=initial["recipients"][0]["grantId"].clone();
    let incoming=api(&app,"GET","/api/v1/shared-with-me",&b,None,StatusCode::OK).await;
    assert_eq!(incoming["items"][0]["grantId"],source);assert!(incoming["items"][0].get("recipients").is_none());
    api(&app,"GET",&share_path,&b,None,StatusCode::NOT_FOUND).await;
    api(&app,"PATCH",&note_path,&b,Some(json!({"expectedVersion":1,"title":"Bob edited"})),StatusCode::OK).await;
    let delegated=|permissions:Value|json!({"recipients":[{"userId":charlie,"sourceGrantId":source,"permissions":permissions}]});
    api(&app,"POST",&note_shares,&b,Some(delegated(json!({}))),StatusCode::FORBIDDEN).await;
    // A separate share-only grant cannot be combined with the original edit-only grant.
    let other=api(&app,"POST",&root_shares,&a,Some(json!({"recipients":[{"userId":bob,"permissions":{"share":true}}]})),StatusCode::CREATED).await;
    api(&app,"POST",&note_shares,&b,Some(json!({"recipients":[{"userId":charlie,"sourceGrantId":other["recipients"][0]["grantId"],"permissions":{"edit":true}}]})),StatusCode::FORBIDDEN).await;
    api(&app,"POST",&note_shares,&b,Some(delegated(json!({}))),StatusCode::FORBIDDEN).await;
    let other_path=format!("/api/v1/shares/{}?expectedVersion=1",other["id"].as_str().unwrap());
    api(&app,"DELETE",&other_path,&a,None,StatusCode::NO_CONTENT).await;
    let recipients=api(&app,"GET",&format!("{share_path}/recipients"),&a,None,StatusCode::OK).await;
    assert_eq!(recipients["version"],1);assert_eq!(recipients["recipients"][0]["grantId"],source);
    api(&app,"GET",&format!("{share_path}/recipients"),&b,None,StatusCode::NOT_FOUND).await;
    let list=api(&app,"GET",&root_shares,&a,None,StatusCode::OK).await;
    assert!(list["items"].as_array().unwrap().iter().any(|x|x["id"]==initial["id"]));
    let outgoing=api(&app,"GET","/api/v1/shared-by-me",&a,None,StatusCode::OK).await;
    assert!(outgoing["items"].as_array().unwrap().iter().any(|x|x["id"]==initial["id"]));
    api(&app,"POST",&note_shares,&a,Some(json!({"recipients":[{"userId":charlie,"permissions":{"createChildren":true}}]})),StatusCode::FORBIDDEN).await;
    api(&app,"PATCH",&bob_path,&a,Some(json!({"expectedVersion":1,"permissions":{"edit":true,"share":true}})),StatusCode::OK).await;
    api(&app,"POST",&note_shares,&b,Some(delegated(json!({"share":true}))),StatusCode::FORBIDDEN).await;
    api(&app,"POST",&note_shares,&b,Some(delegated(json!({"readHistory":true}))),StatusCode::FORBIDDEN).await;
    let child=api(&app,"POST",&note_shares,&b,Some(delegated(json!({"edit":true}))),StatusCode::CREATED).await;
    let child_path=format!("/api/v1/shares/{}",child["id"].as_str().unwrap());let child_grant=child["recipients"][0]["grantId"].clone();
    let visible=api(&app,"GET",&note_path,&c,None,StatusCode::OK).await;assert!(visible["parentId"].is_null());
    api(&app,"GET",&child_path,&c,None,StatusCode::NOT_FOUND).await;
    api(&app,"PATCH",&child_path,&a,Some(json!({"expectedVersion":1,"recipients":[{"userId":david}]})),StatusCode::FORBIDDEN).await;
    let direct=api(&app,"POST",&note_shares,&a,Some(json!({"recipients":[{"userId":charlie}]})),StatusCode::CREATED).await;
    let direct_path=format!("/api/v1/shares/{}",direct["id"].as_str().unwrap());
    // Downgrade edit while retaining share: child remains read-only; upgrades do not restore edit.
    api(&app,"PATCH",&bob_path,&a,Some(json!({"expectedVersion":2,"permissions":{"share":true}})),StatusCode::OK).await;
    let reduced=api(&app,"GET",&child_path,&b,None,StatusCode::OK).await;
    assert_eq!(reduced["version"],2);assert_eq!(reduced["recipients"][0]["permissions"]["edit"],false);
    api(&app,"PATCH",&note_path,&c,Some(json!({"expectedVersion":2,"title":"Denied"})),StatusCode::FORBIDDEN).await;
    api(&app,"PATCH",&bob_path,&a,Some(json!({"expectedVersion":3,"permissions":{"share":true,"edit":true,"delegateSharing":true}})),StatusCode::OK).await;
    let reduced=api(&app,"GET",&child_path,&b,None,StatusCode::OK).await;assert_eq!(reduced["version"],2);assert_eq!(reduced["recipients"][0]["permissions"]["edit"],false);
    // Delegate across two edges; later remove delegation while retaining share.
    let child_recipient=format!("{child_path}/recipients/{}",charlie.as_str().unwrap());
    api(&app,"PATCH",&child_recipient,&b,Some(json!({"expectedVersion":2,"permissions":{"share":true,"edit":true}})),StatusCode::OK).await;
    let grand=api(&app,"POST",&note_shares,&c,Some(json!({"recipients":[{"userId":david,"sourceGrantId":child_grant}]})),StatusCode::CREATED).await;
    let grand_path=format!("/api/v1/shares/{}",grand["id"].as_str().unwrap());
    api(&app,"GET",&note_path,&d,None,StatusCode::OK).await;
    api(&app,"PATCH",&bob_path,&a,Some(json!({"expectedVersion":4,"permissions":{"share":true,"edit":true}})),StatusCode::OK).await;
    let grand=api(&app,"GET",&grand_path,&a,None,StatusCode::OK).await;assert_eq!(grand["version"],2);assert_eq!(grand["recipients"],json!([]));
    api(&app,"GET",&note_path,&d,None,StatusCode::NOT_FOUND).await;
    // Revoke share authority entirely. Independent direct access survives.
    api(&app,"PATCH",&bob_path,&a,Some(json!({"expectedVersion":5,"permissions":{"edit":true}})),StatusCode::OK).await;
    let revoked=api(&app,"GET",&child_path,&a,None,StatusCode::OK).await;assert_eq!(revoked["version"],5);assert_eq!(revoked["recipients"],json!([]));
    api(&app,"GET",&note_path,&c,None,StatusCode::OK).await;
    let history=api(&app,"GET",&format!("{child_path}/history"),&a,None,StatusCode::OK).await;
    assert!(history["items"].as_array().unwrap().iter().any(|x|x["action"]=="share.cascade_revoke"));
    api(&app,"DELETE",&format!("{direct_path}?expectedVersion=1"),&a,None,StatusCode::NO_CONTENT).await;
    api(&app,"GET",&note_path,&c,None,StatusCode::NOT_FOUND).await;
    // Replace recipient set atomically, reject duplicates, stale versions, impersonation.
    api(&app,"PATCH",&share_path,&a,Some(json!({"expectedVersion":6,"recipients":[{"userId":david},{"userId":david}]})),StatusCode::BAD_REQUEST).await;
    api(&app,"PATCH",&share_path,&a,Some(json!({"expectedVersion":5,"recipients":[{"userId":david}]})),StatusCode::CONFLICT).await;
    let replaced=api(&app,"PATCH",&share_path,&a,Some(json!({"expectedVersion":6,"recipients":[{"userId":david}]})),StatusCode::OK).await;
    assert_eq!(replaced["version"],7);assert_eq!(replaced["recipients"][0]["userId"],david);
    api(&app,"GET",&note_path,&b,None,StatusCode::NOT_FOUND).await;
    api(&app,"GET",&note_path,&d,None,StatusCode::OK).await;
    let added=api(&app,"POST",&format!("{share_path}/recipients"),&a,Some(json!({"expectedVersion":7,"recipients":[{"userId":bob,"permissions":{"share":true}}]})),StatusCode::OK).await;
    let new_bob=added["recipients"].as_array().unwrap().iter().find(|x|x["userId"]==bob).unwrap();assert_ne!(new_bob["grantId"],source);
    api(&app,"GET",&note_path,&c,None,StatusCode::NOT_FOUND).await;
    let child=api(&app,"POST","/api/v1/notes",&a,Some(json!({"title":"New inherited","contentFormat":"plain_text","contentSchemaVersion":1,"content":{"text":"new"},"collectionId":folder_id,"acceptInheritedAccess":true})),StatusCode::CREATED).await;
    let child_note=format!("/api/v1/notes/{}",child["id"].as_str().unwrap());api(&app,"GET",&child_note,&b,None,StatusCode::OK).await;
    api(&app,"GET",&child_note,&d,None,StatusCode::OK).await;
    let david_grant=added["recipients"].as_array().unwrap().iter().find(|x|x["userId"]==david).unwrap()["grantId"].as_str().unwrap();
    let leave=format!("{share_path}/grants/{david_grant}/leave?expectedVersion=8");
    api(&app,"DELETE",&leave,&b,None,StatusCode::NOT_FOUND).await;
    api(&app,"DELETE",&leave,&d,None,StatusCode::NO_CONTENT).await;
    api(&app,"GET",&note_path,&d,None,StatusCode::NOT_FOUND).await;
    // Two concurrent share edits with same version: exactly one commits.
    let req=|edit:bool|Request::builder().method("PATCH").uri(bob_path.as_str()).header("authorization",format!("Bearer {a}")).header("content-type","application/json").body(Body::from(json!({"expectedVersion":9,"permissions":{"edit":edit,"share":true}}).to_string())).unwrap();
    let (x,y)=tokio::join!(app.clone().oneshot(req(true)),app.clone().oneshot(req(false)));
    let mut statuses=[x.unwrap().status().as_u16(),y.unwrap().status().as_u16()];statuses.sort();assert_eq!(statuses,[200,409]);
    api(&app,"DELETE",&format!("{bob_path}?expectedVersion=10"),&a,None,StatusCode::NO_CONTENT).await;
    api(&app,"GET",&note_path,&b,None,StatusCode::NOT_FOUND).await;
    api(&app,"GET",&child_note,&b,None,StatusCode::NOT_FOUND).await;
    task.abort();pool.close().await;
}

#[tokio::test]
#[ignore = "requires disposable PostgreSQL; synthetic OIDC"]
async fn sharing_revoke_races_and_dormant_grants() {
    use notes_service::database::{runtime_pool,schema_ready};
    assert_eq!(std::env::var("NOTES_TEST_FRESH_DATABASE").as_deref(),Ok("1"));
    let pool=runtime_pool().unwrap().unwrap();assert!(schema_ready(&pool).await);
    let (mock,provider,task)=mock().await;let app=router_with_services(Some(pool.clone()),Some(provider));
    let token=|sub:&str|{let mut c=claims(&mock.issuer);c["sub"]=json!(sub);signed(&c,"one","at+jwt",TEST_PRIVATE_1)};
    let a=token("race-alice");let b=token("race-bob");let c=token("race-charlie");
    let bob=api(&app,"GET","/api/v1/users/me",&b,None,StatusCode::OK).await["id"].clone();
    let charlie=api(&app,"GET","/api/v1/users/me",&c,None,StatusCode::OK).await["id"].clone();
    let note=api(&app,"POST","/api/v1/notes",&a,Some(json!({"title":"Race","contentFormat":"plain_text","contentSchemaVersion":1,"content":{"text":"original"}})),StatusCode::CREATED).await;
    let path=format!("/api/v1/notes/{}",note["id"].as_str().unwrap());let shares=format!("{path}/shares");
    let source=api(&app,"POST",&shares,&a,Some(json!({"recipients":[{"userId":bob,"permissions":{"edit":true,"share":true}}]})),StatusCode::CREATED).await;
    let config=format!("/api/v1/shares/{}",source["id"].as_str().unwrap());let grant=source["recipients"][0]["grantId"].clone();
    let request=|method:&str,uri:&str,token:&str,payload:Option<Value>|Request::builder().method(method).uri(uri).header("authorization",format!("Bearer {token}")).header("content-type","application/json").body(payload.map(|v|Body::from(v.to_string())).unwrap_or_else(Body::empty)).unwrap();
    let revoke=format!("{config}?expectedVersion=1");
    let (revoke,save,reshare,listing)=tokio::join!(
        app.clone().oneshot(request("DELETE",&revoke,&a,None)),
        app.clone().oneshot(request("PATCH",&path,&b,Some(json!({"expectedVersion":1,"title":"Race save"})))),
        app.clone().oneshot(request("POST",&shares,&b,Some(json!({"recipients":[{"userId":charlie,"sourceGrantId":grant}]})))),
        app.clone().oneshot(request("GET","/api/v1/shared-with-me",&b,None)));
    assert_eq!(revoke.unwrap().status(),StatusCode::NO_CONTENT);
    assert!(matches!(save.unwrap().status().as_u16(),200|404));
    assert!(matches!(reshare.unwrap().status().as_u16(),201|404));
    assert_eq!(listing.unwrap().status(),StatusCode::OK);
    for t in [&b,&c] {api(&app,"GET",&path,t,None,StatusCode::NOT_FOUND).await;}
    assert_eq!(api(&app,"GET","/api/v1/shared-with-me",&b,None,StatusCode::OK).await["items"],json!([]));
    let denied=api(&app,"PATCH",&path,&b,Some(json!({"expectedVersion":1,"title":"Denied"})),StatusCode::NOT_FOUND).await;assert!(denied["error"].get("currentVersion").is_none());
    // A later share uses a new source; ordinary trash makes valid grants dormant.
    let source=api(&app,"POST",&shares,&a,Some(json!({"recipients":[{"userId":bob,"permissions":{"share":true}}]})),StatusCode::CREATED).await;
    let config=format!("/api/v1/shares/{}",source["id"].as_str().unwrap());
    let child=api(&app,"POST",&shares,&b,Some(json!({"recipients":[{"userId":charlie,"sourceGrantId":source["recipients"][0]["grantId"]}]})),StatusCode::CREATED).await;
    let child_path=format!("/api/v1/shares/{}",child["id"].as_str().unwrap());
    let current=api(&app,"GET",&path,&a,None,StatusCode::OK).await["version"].as_i64().unwrap();
    api(&app,"DELETE",&format!("{path}?expectedVersion={current}"),&a,None,StatusCode::NO_CONTENT).await;
    api(&app,"DELETE",&format!("{config}?expectedVersion=1"),&a,None,StatusCode::NO_CONTENT).await;
    let child=api(&app,"GET",&child_path,&a,None,StatusCode::OK).await;assert_eq!(child["recipients"],json!([]));
    api(&app,"POST",&format!("{path}/restore"),&a,Some(json!({"expectedVersion":current+1,"confirmExposure":true})),StatusCode::OK).await;
    for t in [&b,&c] {api(&app,"GET",&path,t,None,StatusCode::NOT_FOUND).await;}
    task.abort();pool.close().await;
}

#[tokio::test]
#[ignore = "requires disposable PostgreSQL; synthetic OIDC"]
async fn organization_duplicate_archive_and_purge() {
    use notes_service::database::{runtime_pool,schema_ready};
    use sqlx::{Connection,PgConnection};
    assert_eq!(std::env::var("NOTES_TEST_FRESH_DATABASE").as_deref(),Ok("1"));
    let pool=runtime_pool().unwrap().unwrap();assert!(schema_ready(&pool).await);
    let (mock,provider,task)=mock().await;let app=router_with_services(Some(pool.clone()),Some(provider));
    let token=|sub:&str|{let mut c=claims(&mock.issuer);c["sub"]=json!(sub);signed(&c,"one","at+jwt",TEST_PRIVATE_1)};
    let a=token("org-alice");let b=token("org-bob");let c=token("org-charlie");
    let bob=api(&app,"GET","/api/v1/users/me",&b,None,StatusCode::OK).await["id"].clone();
    let charlie=api(&app,"GET","/api/v1/users/me",&c,None,StatusCode::OK).await["id"].clone();
    let root=api(&app,"POST","/api/v1/collections",&a,Some(json!({"name":"Organization"})),StatusCode::CREATED).await;
    let root_id=root["id"].as_str().unwrap();let root_path=format!("/api/v1/collections/{root_id}");
    let n=api(&app,"POST","/api/v1/notes",&a,Some(json!({"title":"Organize","contentFormat":"plain_text","contentSchemaVersion":1,"content":{"text":"original"},"collectionId":root_id})),StatusCode::CREATED).await;
    let nid=n["id"].as_str().unwrap();let path=format!("/api/v1/notes/{nid}");
    let tag=api(&app,"POST","/api/v1/tags",&a,Some(json!({"label":"Work"})),StatusCode::CREATED).await;
    let tag_id=tag["id"].as_str().unwrap();let tag_path=format!("/api/v1/tags/{tag_id}");
    api(&app,"POST","/api/v1/tags",&a,Some(json!({"label":"work"})),StatusCode::CONFLICT).await;
    let private=api(&app,"POST","/api/v1/tags",&a,Some(json!({"label":"Private"})),StatusCode::CREATED).await;
    let tag_route=format!("{path}/tags");
    let changed=api(&app,"POST",&tag_route,&a,Some(json!({"tagId":tag_id,"expectedVersion":1})),StatusCode::OK).await;assert_eq!(changed["version"],2);
    let share=api(&app,"POST",&format!("{root_path}/shares"),&a,Some(json!({"recipients":[{"userId":bob,"permissions":{"edit":true}}]})),StatusCode::CREATED).await;
    let sp=format!("/api/v1/shares/{}",share["id"].as_str().unwrap());
    assert_eq!(api(&app,"GET","/api/v1/tags",&b,None,StatusCode::OK).await["items"],json!([]));
    assert_eq!(api(&app,"GET",&tag_route,&b,None,StatusCode::OK).await["items"][0]["id"],tag["id"]);
    api(&app,"POST",&tag_route,&b,Some(json!({"tagId":private["id"],"expectedVersion":2})),StatusCode::NOT_FOUND).await;
    api(&app,"PATCH",&tag_path,&b,Some(json!({"label":"Not yours"})),StatusCode::NOT_FOUND).await;
    api(&app,"DELETE",&format!("{tag_route}/{tag_id}?expectedVersion=1"),&b,None,StatusCode::CONFLICT).await;
    api(&app,"PUT",&format!("{path}/favorite"),&b,None,StatusCode::NO_CONTENT).await;
    api(&app,"PUT",&format!("{root_path}/pin"),&b,None,StatusCode::NO_CONTENT).await;
    assert_eq!(api(&app,"GET","/api/v1/favorites",&b,None,StatusCode::OK).await["items"][0]["id"],n["id"]);
    assert_eq!(api(&app,"GET","/api/v1/favorites",&a,None,StatusCode::OK).await["items"],json!([]));
    api(&app,"POST",&format!("{path}/duplicate"),&b,Some(json!({"expectedVersion":2})),StatusCode::FORBIDDEN).await;
    api(&app,"PATCH",&format!("{sp}/recipients/{}",bob.as_str().unwrap()),&a,Some(json!({"expectedVersion":1,"permissions":{"edit":true,"duplicate":true}})),StatusCode::OK).await;
    let copy=api(&app,"POST",&format!("{root_path}/duplicate"),&b,Some(json!({"expectedVersion":1})),StatusCode::CREATED).await;
    assert_ne!(copy["id"],root["id"]);assert_eq!(copy["ownerId"],bob);assert_eq!(copy["version"],1);
    let copy_path=format!("/api/v1/collections/{}",copy["id"].as_str().unwrap());
    let children=api(&app,"GET",&format!("{copy_path}/notes"),&b,None,StatusCode::OK).await;
    let copied_id=children["items"][0]["id"].as_str().unwrap();assert_ne!(copied_id,nid);
    let copied=api(&app,"GET",&format!("/api/v1/notes/{copied_id}"),&b,None,StatusCode::OK).await;assert_eq!(copied["content"],n["content"]);assert_eq!(copied["version"],1);
    api(&app,"GET",&copy_path,&a,None,StatusCode::NOT_FOUND).await;
    api(&app,"GET",&copy_path,&c,None,StatusCode::NOT_FOUND).await;
    let dest=api(&app,"POST","/api/v1/collections",&b,Some(json!({"name":"Shared destination"})),StatusCode::CREATED).await;
    let dest_id=dest["id"].as_str().unwrap();
    api(&app,"POST",&format!("/api/v1/collections/{dest_id}/shares"),&b,Some(json!({"recipients":[{"userId":charlie}]})),StatusCode::CREATED).await;
    api(&app,"POST",&format!("{path}/duplicate"),&b,Some(json!({"expectedVersion":2,"destinationCollectionId":dest_id,"confirmExposure":true})),StatusCode::FORBIDDEN).await;
    let archived=api(&app,"POST",&format!("{path}/archive"),&b,Some(json!({"expectedVersion":2})),StatusCode::OK).await;assert_eq!(archived["version"],3);
    assert_eq!(api(&app,"GET","/api/v1/favorites",&b,None,StatusCode::OK).await["items"],json!([]));
    api(&app,"POST",&format!("{path}/unarchive"),&a,Some(json!({"expectedVersion":3})),StatusCode::OK).await;
    api(&app,"DELETE",&format!("{tag_route}/{tag_id}?expectedVersion=4"),&b,None,StatusCode::OK).await;
    api(&app,"POST",&tag_route,&a,Some(json!({"tagId":tag_id,"expectedVersion":5})),StatusCode::OK).await;
    api(&app,"DELETE",&tag_path,&a,None,StatusCode::NO_CONTENT).await;
    assert_eq!(api(&app,"GET",&path,&a,None,StatusCode::OK).await["version"],7);
    api(&app,"DELETE",&format!("{sp}?expectedVersion=2"),&a,None,StatusCode::NO_CONTENT).await;
    assert_eq!(api(&app,"GET","/api/v1/favorites",&b,None,StatusCode::OK).await["items"],json!([]));
    assert_eq!(api(&app,"GET","/api/v1/pins",&b,None,StatusCode::OK).await["items"],json!([]));
    api(&app,"DELETE",&format!("{root_path}?expectedVersion=1"),&a,None,StatusCode::NO_CONTENT).await;
    assert_eq!(api(&app,"GET","/api/v1/trash",&b,None,StatusCode::OK).await["items"],json!([]));
    let trash=api(&app,"GET","/api/v1/trash?type=collection",&a,None,StatusCode::OK).await;assert_eq!(trash["items"][0]["id"],root["id"]);
    let purge=format!("/api/v1/trash/{root_id}");
    api(&app,"DELETE",&format!("{purge}?expectedVersion=2&confirm=true"),&b,None,StatusCode::NOT_FOUND).await;
    api(&app,"DELETE",&format!("{purge}?expectedVersion=2&confirm=false"),&a,None,StatusCode::BAD_REQUEST).await;
    api(&app,"DELETE",&format!("{purge}?expectedVersion=1&confirm=true"),&a,None,StatusCode::CONFLICT).await;
    api(&app,"DELETE",&format!("{purge}?expectedVersion=2&confirm=true"),&a,None,StatusCode::NO_CONTENT).await;
    let mut conn=PgConnection::connect(&std::env::var("NOTES_MIGRATION_DATABASE_URL").unwrap()).await.unwrap();
    let exists:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM public.note_revisions WHERE note_id=$1::uuid)").bind(nid).fetch_one(&mut conn).await.unwrap();assert!(!exists);
    api(&app,"GET",&format!("/api/v1/notes/{copied_id}"),&b,None,StatusCode::OK).await;
    task.abort();pool.close().await;
}

#[tokio::test]
#[ignore = "requires disposable PostgreSQL; synthetic OIDC"]
async fn organization_purge_restore_race_and_older_batches() {
    use notes_service::database::{runtime_pool,schema_ready};
    assert_eq!(std::env::var("NOTES_TEST_FRESH_DATABASE").as_deref(),Ok("1"));
    let pool=runtime_pool().unwrap().unwrap();assert!(schema_ready(&pool).await);
    let (mock,provider,task)=mock().await;let app=router_with_services(Some(pool.clone()),Some(provider));
    let mut claims=claims(&mock.issuer);claims["sub"]=json!("org-purge-race-owner");let a=signed(&claims,"one","at+jwt",TEST_PRIVATE_1);
    let root=api(&app,"POST","/api/v1/collections",&a,Some(json!({"name":"Purge race"})),StatusCode::CREATED).await;
    let rid=root["id"].as_str().unwrap();let path=format!("/api/v1/collections/{rid}");
    let n=api(&app,"POST","/api/v1/notes",&a,Some(json!({"title":"Older batch","contentFormat":"plain_text","contentSchemaVersion":1,"content":{"text":"older"},"collectionId":rid})),StatusCode::CREATED).await;
    let nid=n["id"].as_str().unwrap();let note=format!("/api/v1/notes/{nid}");
    api(&app,"DELETE",&format!("{note}?expectedVersion=1"),&a,None,StatusCode::NO_CONTENT).await;
    api(&app,"DELETE",&format!("{path}?expectedVersion=1"),&a,None,StatusCode::NO_CONTENT).await;
    let purge=format!("/api/v1/trash/{rid}?expectedVersion=2&confirm=true");let restore=format!("{path}/restore");
    let req=|method:&str,uri:&str,body:Body|Request::builder().method(method).uri(uri).header("authorization",format!("Bearer {a}")).header("content-type","application/json").body(body).unwrap();
    let (x,y)=tokio::join!(app.clone().oneshot(req("DELETE",&purge,Body::empty())),app.clone().oneshot(req("POST",&restore,Body::from(json!({"expectedVersion":2}).to_string()))));
    let x=x.unwrap().status();let y=y.unwrap().status();
    assert!((x==StatusCode::NO_CONTENT&&y==StatusCode::NOT_FOUND)||(x==StatusCode::NOT_FOUND&&y==StatusCode::OK),"purge {x}; restore {y}");
    let trash=api(&app,"GET","/api/v1/trash",&a,None,StatusCode::OK).await;
    let contains=trash["items"].as_array().unwrap().iter().any(|v|v["id"]==n["id"]);
    if x==StatusCode::NO_CONTENT {assert!(!contains);} else {
        assert!(contains,"restoring the collection must not restore the independently deleted note");
        api(&app,"DELETE",&format!("{path}?expectedVersion=3"),&a,None,StatusCode::NO_CONTENT).await;
        api(&app,"DELETE",&format!("/api/v1/trash/{rid}?expectedVersion=4&confirm=true"),&a,None,StatusCode::NO_CONTENT).await;
    }
    api(&app,"POST",&format!("{note}/restore"),&a,Some(json!({"expectedVersion":2})),StatusCode::NOT_FOUND).await;
    task.abort();pool.close().await;
}

#[tokio::test]
#[ignore = "requires disposable PostgreSQL; synthetic OIDC"]
async fn search_filters_pagination_and_revocation() {
    use notes_service::database::{runtime_pool,schema_ready};
    assert_eq!(std::env::var("NOTES_TEST_FRESH_DATABASE").as_deref(),Ok("1"));
    let pool=runtime_pool().unwrap().unwrap();assert!(schema_ready(&pool).await);
    let (mock,provider,task)=mock().await;let app=router_with_services(Some(pool.clone()),Some(provider));
    let token=|sub:&str|{let mut c=claims(&mock.issuer);c["sub"]=json!(sub);signed(&c,"one","at+jwt",TEST_PRIVATE_1)};
    let a=token("search-alice");let b=token("search-bob");let c=token("search-charlie");
    let bob=api(&app,"GET","/api/v1/users/me",&b,None,StatusCode::OK).await["id"].clone();
    let root=api(&app,"POST","/api/v1/collections",&a,Some(json!({"name":"Café workspace"})),StatusCode::CREATED).await;
    let rid=root["id"].as_str().unwrap();let rp=format!("/api/v1/collections/{rid}");
    let mut ids=Vec::new();
    for (title,format,content) in [
        ("Alpha","plain_text",json!({"text":"café notebook"})),
        ("Beta","markdown",json!({"text":"# café\n\n**notebook**"})),
        ("Gamma","rich_text",json!({"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"café notebook"}]}]})),
    ] {
        let note=api(&app,"POST","/api/v1/notes",&a,Some(json!({"title":title,"contentFormat":format,"contentSchemaVersion":1,"content":content,"collectionId":rid})),StatusCode::CREATED).await;
        ids.push(note["id"].as_str().unwrap().to_owned());
    }
    let private=api(&app,"POST","/api/v1/notes",&a,Some(json!({"title":"Private café notebook","contentFormat":"plain_text","contentSchemaVersion":1,"content":{"text":"secretneedle"}})),StatusCode::CREATED).await;
    let tag=api(&app,"POST","/api/v1/tags",&a,Some(json!({"label":"Search fixture"})),StatusCode::CREATED).await;
    let tag_id=tag["id"].as_str().unwrap();let np=format!("/api/v1/notes/{}",ids[0]);
    api(&app,"POST",&format!("{np}/tags"),&a,Some(json!({"tagId":tag_id,"expectedVersion":1})),StatusCode::OK).await;
    let direct=api(&app,"POST",&format!("{np}/shares"),&a,Some(json!({"recipients":[{"userId":bob}]})),StatusCode::CREATED).await;
    let direct_path=format!("/api/v1/shares/{}",direct["id"].as_str().unwrap());
    let term="/api/v1/search?q=caf%C3%A9";
    let hidden=api(&app,"GET",term,&b,None,StatusCode::OK).await;
    assert_eq!(hidden["items"].as_array().unwrap().len(),1);assert!(hidden["items"][0]["parentId"].is_null());
    assert!(hidden["items"][0].get("content").is_none());
    let share=api(&app,"POST",&format!("{rp}/shares"),&a,Some(json!({"recipients":[{"userId":bob,"permissions":{"edit":true}}]})),StatusCode::CREATED).await;
    let sp=format!("/api/v1/shares/{}",share["id"].as_str().unwrap());
    let results=api(&app,"GET",term,&b,None,StatusCode::OK).await;
    assert_eq!(results["items"].as_array().unwrap().len(),4);
    assert!(!results.to_string().contains(private["id"].as_str().unwrap()));
    assert_eq!(api(&app,"GET",term,&c,None,StatusCode::OK).await["items"],json!([]));
    assert_eq!(api(&app,"GET","/api/v1/search?q=secretneedle",&b,None,StatusCode::OK).await["items"],json!([]));
    assert_eq!(api(&app,"GET",&format!("{term}&type=collection"),&b,None,StatusCode::OK).await["items"][0]["id"],root["id"]);
    let base=format!("{term}&type=note&sort=name&limit=1");
    let first=api(&app,"GET",&base,&b,None,StatusCode::OK).await;assert_eq!(first["items"][0]["id"],ids[0]);
    let cursor=first["nextCursor"].as_str().unwrap();
    let second=api(&app,"GET",&format!("{base}&cursor={cursor}"),&b,None,StatusCode::OK).await;assert_eq!(second["items"][0]["id"],ids[1]);
    let third=api(&app,"GET",&format!("{base}&cursor={}",second["nextCursor"].as_str().unwrap()),&b,None,StatusCode::OK).await;assert_eq!(third["items"][0]["id"],ids[2]);assert!(third["nextCursor"].is_null());
    api(&app,"GET",&format!("{base}&cursor={cursor}"),&c,None,StatusCode::BAD_REQUEST).await;
    api(&app,"GET",&format!("{base}&favorite=true&cursor={cursor}"),&b,None,StatusCode::BAD_REQUEST).await;
    for invalid in ["/api/v1/search","/api/v1/search?q=%21%21","/api/v1/search?q=x&cursor=invalid","/api/v1/search?q=x&limit=101","/api/v1/search?q=x&sort=invalid","/api/v1/search?q=x&type=collection&tagId=00000000-0000-0000-0000-000000000001"] {
        api(&app,"GET",invalid,&b,None,StatusCode::BAD_REQUEST).await;
    }
    api(&app,"PUT",&format!("{np}/favorite"),&b,None,StatusCode::NO_CONTENT).await;
    api(&app,"PUT",&format!("{np}/pin"),&b,None,StatusCode::NO_CONTENT).await;
    let filtered=format!("/api/v1/notes?collectionId={rid}&tagId={tag_id}&favorite=true&pinned=true");
    assert_eq!(api(&app,"GET",&filtered,&b,None,StatusCode::OK).await["items"][0]["id"],ids[0]);
    assert_eq!(api(&app,"GET",&filtered,&a,None,StatusCode::OK).await["items"],json!([]));
    assert_eq!(api(&app,"GET",&format!("{rp}/notes?tagId={tag_id}&favorite=true"),&b,None,StatusCode::OK).await["items"][0]["id"],ids[0]);
    // Updating/restoring current content changes search, not the historical index.
    api(&app,"PATCH",&np,&a,Some(json!({"expectedVersion":2,"contentFormat":"plain_text","contentSchemaVersion":1,"content":{"text":"replacementneedle"}})),StatusCode::OK).await;
    assert_eq!(api(&app,"GET","/api/v1/search?q=replacementneedle",&b,None,StatusCode::OK).await["items"][0]["id"],ids[0]);
    api(&app,"POST",&format!("{np}/revisions/1/restore"),&a,Some(json!({"expectedVersion":3})),StatusCode::OK).await;
    assert_eq!(api(&app,"GET","/api/v1/search?q=replacementneedle",&b,None,StatusCode::OK).await["items"],json!([]));
    api(&app,"POST",&format!("{rp}/archive"),&a,Some(json!({"expectedVersion":1})),StatusCode::OK).await;
    assert_eq!(api(&app,"GET",term,&b,None,StatusCode::OK).await["items"],json!([]));
    assert_eq!(api(&app,"GET",&format!("{term}&archived=true"),&b,None,StatusCode::OK).await["items"].as_array().unwrap().len(),4);
    api(&app,"POST",&format!("{rp}/unarchive"),&a,Some(json!({"expectedVersion":2})),StatusCode::OK).await;
    api(&app,"DELETE",&format!("{sp}?expectedVersion=1"),&a,None,StatusCode::NO_CONTENT).await;
    assert_eq!(api(&app,"GET",term,&b,None,StatusCode::OK).await["items"][0]["id"],ids[0]);
    api(&app,"GET",&filtered,&b,None,StatusCode::NOT_FOUND).await;
    api(&app,"DELETE",&format!("{direct_path}?expectedVersion=1"),&a,None,StatusCode::NO_CONTENT).await;
    assert_eq!(api(&app,"GET",term,&b,None,StatusCode::OK).await["items"],json!([]));
    assert_eq!(api(&app,"GET",&format!("{base}&cursor={cursor}"),&b,None,StatusCode::OK).await["items"],json!([]));
    api(&app,"DELETE",&format!("{np}?expectedVersion=4"),&a,None,StatusCode::NO_CONTENT).await;
    let owner=api(&app,"GET",&format!("{term}&archived=true"),&a,None,StatusCode::OK).await;
    assert!(!owner["items"].as_array().unwrap().iter().any(|v|v["id"]==ids[0]));
    task.abort();pool.close().await;
}

#[tokio::test]
#[ignore = "requires migrated disposable PostgreSQL and local filesystem; synthetic OIDC"]
async fn attachments_roundtrip_history_duplicate_purge_and_revocation() {
    use notes_service::{database::{runtime_pool,schema_ready},storage::{LocalStorage,reconcile},router_with_storage};
    use uuid::Uuid;
    assert_eq!(std::env::var("NOTES_TEST_FRESH_DATABASE").as_deref(),Ok("1"));
    let pool=runtime_pool().unwrap().unwrap();assert!(schema_ready(&pool).await);
    let root=std::env::temp_dir().join(format!("notes-api-attachments-{}",Uuid::new_v4()));
    let store=LocalStorage::open(&root).unwrap();
    let (mock,provider,task)=mock().await;let app=router_with_storage(Some(pool.clone()),Some(provider),Some(store.clone()));
    let token=|sub:&str|{let mut c=claims(&mock.issuer);c["sub"]=json!(sub);signed(&c,"one","at+jwt",TEST_PRIVATE_1)};
    let a=token("attachments-alice");let b=token("attachments-bob");
    let bob=api(&app,"GET","/api/v1/users/me",&b,None,StatusCode::OK).await["id"].clone();
    let n=api(&app,"POST","/api/v1/notes",&a,Some(json!({"title":"File note","contentFormat":"plain_text","contentSchemaVersion":1,"content":{"text":"initial"}})),StatusCode::CREATED).await;
    let path=format!("/api/v1/notes/{}",n["id"].as_str().unwrap());
    let upload=|version:i64,name:&str,token:&str|Request::builder().method("POST").uri(format!("{path}/attachments?expectedVersion={version}")).header("authorization",format!("Bearer {token}"))
        .header("content-type","multipart/form-data; boundary=notes-boundary")
        .body(Body::from(format!("--notes-boundary\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\nContent-Type: text/html\r\n\r\nabc\r\n--notes-boundary--\r\n"))).unwrap();
    assert_eq!(app.clone().oneshot(upload(1,"secret.txt",&b)).await.unwrap().status(),StatusCode::NOT_FOUND);
    assert_eq!(app.clone().oneshot(upload(1,"../bad",&a)).await.unwrap().status(),StatusCode::BAD_REQUEST);
    let r=app.clone().oneshot(upload(1,"sample.txt",&a)).await.unwrap();assert_eq!(r.status(),StatusCode::CREATED);
    let attachment:Value=serde_json::from_slice(&to_bytes(r.into_body(),4096).await.unwrap()).unwrap();
    assert_eq!(attachment["noteVersion"],2);assert_eq!(attachment["sha256"],"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    let aid=attachment["id"].as_str().unwrap();let ap=format!("/api/v1/attachments/{aid}");
    assert_eq!(app.clone().oneshot(upload(1,"stale.txt",&a)).await.unwrap().status(),StatusCode::CONFLICT);
    api(&app,"GET",&ap,&b,None,StatusCode::NOT_FOUND).await;
    let download=|url:&str,token:&str|Request::builder().uri(format!("{url}/content")).header("authorization",format!("Bearer {token}")).body(Body::empty()).unwrap();
    let r=app.clone().oneshot(download(&ap,&a)).await.unwrap();assert_eq!(r.status(),StatusCode::OK);assert_eq!(r.headers()["content-type"],"application/octet-stream");assert_eq!(&to_bytes(r.into_body(),100).await.unwrap()[..],b"abc");
    let reference=json!({"text":format!("[file](attachment:{aid})")});
    api(&app,"POST","/api/v1/notes",&a,Some(json!({"title":"Foreign ref","contentFormat":"markdown","contentSchemaVersion":1,"content":reference})),StatusCode::UNPROCESSABLE_ENTITY).await;
    api(&app,"PATCH",&path,&a,Some(json!({"expectedVersion":2,"contentFormat":"markdown","contentSchemaVersion":1,"content":reference})),StatusCode::OK).await;
    api(&app,"DELETE",&format!("{ap}?expectedVersion=3"),&a,None,StatusCode::UNPROCESSABLE_ENTITY).await;
    let share=api(&app,"POST",&format!("{path}/shares"),&a,Some(json!({"recipients":[{"userId":bob,"permissions":{"duplicate":true}}]})),StatusCode::CREATED).await;
    let sp=format!("/api/v1/shares/{}",share["id"].as_str().unwrap());
    let copy=api(&app,"POST",&format!("{path}/duplicate"),&b,Some(json!({"expectedVersion":3})),StatusCode::CREATED).await;
    let cp=format!("/api/v1/notes/{}",copy["id"].as_str().unwrap());
    let copies=api(&app,"GET",&format!("{cp}/attachments"),&b,None,StatusCode::OK).await;
    let cid=copies["items"][0]["id"].as_str().unwrap();assert_ne!(cid,aid);assert!(copy["content"]["text"].as_str().unwrap().contains(cid));
    let cap=format!("/api/v1/attachments/{cid}");
    api(&app,"PATCH",&path,&a,Some(json!({"expectedVersion":3,"contentFormat":"plain_text","contentSchemaVersion":1,"content":{"text":"removed link"}})),StatusCode::OK).await;
    api(&app,"DELETE",&format!("{ap}?expectedVersion=4"),&a,None,StatusCode::NO_CONTENT).await;
    api(&app,"GET",&ap,&b,None,StatusCode::NOT_FOUND).await;
    api(&app,"GET",&ap,&a,None,StatusCode::OK).await;
    api(&app,"POST",&format!("{path}/revisions/3/restore"),&a,Some(json!({"expectedVersion":5})),StatusCode::OK).await;
    api(&app,"GET",&ap,&b,None,StatusCode::OK).await;
    api(&app,"DELETE",&format!("{sp}?expectedVersion=1"),&a,None,StatusCode::NO_CONTENT).await;
    assert_eq!(app.clone().oneshot(download(&ap,&b)).await.unwrap().status(),StatusCode::NOT_FOUND);
    api(&app,"DELETE",&format!("{path}?expectedVersion=6"),&a,None,StatusCode::NO_CONTENT).await;
    api(&app,"DELETE",&format!("/api/v1/trash/{}?expectedVersion=7&confirm=true",n["id"].as_str().unwrap()),&a,None,StatusCode::NO_CONTENT).await;
    reconcile(&pool,&store).await.unwrap();assert_eq!(app.clone().oneshot(download(&cap,&b)).await.unwrap().status(),StatusCode::OK);
    api(&app,"DELETE",&format!("{cp}?expectedVersion=1"),&b,None,StatusCode::NO_CONTENT).await;
    api(&app,"DELETE",&format!("/api/v1/trash/{}?expectedVersion=2&confirm=true",copy["id"].as_str().unwrap()),&b,None,StatusCode::NO_CONTENT).await;
    reconcile(&pool,&store).await.unwrap();assert!(!std::fs::read_dir(&root).unwrap().any(|e|e.unwrap().path().extension().is_some_and(|s|s=="blob")));
    drop(app);drop(store);std::fs::remove_dir_all(root).unwrap();task.abort();
}

#[tokio::test]
#[ignore = "requires disposable PostgreSQL and local filesystem; synthetic OIDC"]
async fn attachment_abandoned_stage_and_revoked_publication() {
    use notes_service::{database::{runtime_pool,schema_ready,begin_acl},storage::{LocalStorage,reconcile},router_with_storage};
    use sqlx::{Connection,PgConnection};
    use uuid::Uuid;
    assert_eq!(std::env::var("NOTES_TEST_FRESH_DATABASE").as_deref(),Ok("1"));
    let pool=runtime_pool().unwrap().unwrap();assert!(schema_ready(&pool).await);
    let root=std::env::temp_dir().join(format!("notes-abandoned-{}",Uuid::new_v4()));let store=LocalStorage::open(&root).unwrap();
    let (mock,provider,task)=mock().await;let app=router_with_storage(Some(pool.clone()),Some(provider),Some(store.clone()));
    let token=|sub:&str|{let mut c=claims(&mock.issuer);c["sub"]=json!(sub);signed(&c,"one","at+jwt",TEST_PRIVATE_1)};
    let a=token("staging-alice");let b=token("staging-bob");
    let bob=api(&app,"GET","/api/v1/users/me",&b,None,StatusCode::OK).await["id"].as_str().unwrap().parse::<Uuid>().unwrap();
    let n=api(&app,"POST","/api/v1/notes",&a,Some(json!({"title":"Stage","contentFormat":"plain_text","contentSchemaVersion":1,"content":{"text":"stage"}})),StatusCode::CREATED).await;
    let nid=n["id"].as_str().unwrap().parse::<Uuid>().unwrap();let path=format!("/api/v1/notes/{nid}");
    let share=api(&app,"POST",&format!("{path}/shares"),&a,Some(json!({"recipients":[{"userId":bob,"permissions":{"edit":true}}]})),StatusCode::CREATED).await;
    // Emulate interruption exactly after a staged row commits and the file publishes.
    let mut staged=store.stage().await.unwrap();staged.append(b"pending").await.unwrap();let key=staged.key;
    let mut tx=begin_acl(&pool,true).await.unwrap();sqlx::query("SELECT set_config('notes.actor_id',$1,true)").bind(bob.to_string()).execute(&mut *tx).await.unwrap();
    let id:Uuid=sqlx::query_scalar("SELECT public.attachment_stage($1,1,$2,'pending.txt',7,$3)").bind(nid).bind(key).bind(staged.digest()).fetch_one(&mut *tx).await.unwrap();tx.commit().await.unwrap();
    store.publish(&mut staged).await.unwrap();drop(staged);
    api(&app,"GET",&format!("/api/v1/attachments/{id}"),&a,None,StatusCode::NOT_FOUND).await;
    api(&app,"DELETE",&format!("/api/v1/shares/{}?expectedVersion=1",share["id"].as_str().unwrap()),&a,None,StatusCode::NO_CONTENT).await;
    let mut tx=begin_acl(&pool,true).await.unwrap();sqlx::query("SELECT set_config('notes.actor_id',$1,true)").bind(bob.to_string()).execute(&mut *tx).await.unwrap();
    let err=sqlx::query("SELECT public.attachment_publish($1,1,$2,$3)").bind(nid).bind(id).bind(Uuid::new_v4()).execute(&mut *tx).await.unwrap_err();assert_eq!(err.as_database_error().unwrap().code().as_deref(),Some("P0404"));tx.rollback().await.unwrap();
    let mut admin=PgConnection::connect(&std::env::var("NOTES_MIGRATION_DATABASE_URL").unwrap()).await.unwrap();
    sqlx::query("UPDATE public.attachments SET updated_at=now()-interval '16 minutes' WHERE id=$1").bind(id).execute(&mut admin).await.unwrap();
    // Drop all handles to simulate process restart; the new process reconciles.
    drop(app);drop(store);let store=LocalStorage::open(&root).unwrap();reconcile(&pool,&store).await.unwrap();
    assert!(!root.join(format!("{key}.blob")).exists());let remains:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM public.attachments WHERE id=$1)").bind(id).fetch_one(&mut admin).await.unwrap();assert!(!remains);
    drop(store);std::fs::remove_dir_all(root).unwrap();task.abort();
}

#[tokio::test]
#[ignore = "requires migrated disposable PostgreSQL and synthetic provider"]
async fn readiness_requires_configured_storage() {
    let pool=notes_service::database::runtime_pool().unwrap().unwrap();
    assert!(notes_service::database::schema_ready(&pool).await);
    let (_,provider,task)=mock().await;
    let response=router_with_services(Some(pool.clone()),Some(provider.clone())).oneshot(Request::builder().uri("/health/ready").body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(response.status(),StatusCode::SERVICE_UNAVAILABLE);
    let body:Value=serde_json::from_slice(&to_bytes(response.into_body(),4096).await.unwrap()).unwrap();
    assert_eq!(body["error"]["code"],"STORAGE_NOT_READY");
    let root=std::env::temp_dir().join(format!("notes-readiness-{}",uuid::Uuid::new_v4()));
    let storage=notes_service::storage::LocalStorage::open(&root).unwrap();
    let app=notes_service::router_with_storage(Some(pool.clone()),Some(provider),Some(storage.clone()));
    let response=app.oneshot(Request::builder().uri("/health/ready").body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(response.status(),StatusCode::OK);
    drop(storage);std::fs::remove_dir_all(root).unwrap();
    pool.close().await;task.abort();
}
