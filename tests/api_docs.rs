use axum::{body::{Body,to_bytes},http::{Request,StatusCode}};
use notes_service::{router,router_with_options};
use tower::ServiceExt;

#[tokio::test]
async fn documentation_is_opt_in_and_does_not_bypass_authentication() {
    for uri in ["/docs", "/docs/", "/docs/init.js", "/openapi.json"] {
        let r=router().oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(r.status(),StatusCode::NOT_FOUND);
    }
    let app=router_with_options(None,None,None,true);
    for uri in ["/docs", "/docs/", "/docs/init.js", "/docs/swagger-ui.css", "/docs/swagger-ui-bundle.js", "/openapi.json"] {
        let r=app.clone().oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(r.status(),StatusCode::OK,"{uri}");
        assert_eq!(r.headers()["cache-control"],"no-store");
        assert!(r.headers()["content-security-policy"].to_str().unwrap().contains("connect-src 'self'"));
        if uri=="/openapi.json" {
            let body=to_bytes(r.into_body(),2*1024*1024).await.unwrap();
            let spec:serde_json::Value=serde_json::from_slice(&body).unwrap();
            assert_eq!(spec["servers"][0]["url"],"/");
        }
    }
    for (uri,status) in [("/docs/not-an-asset.js",StatusCode::NOT_FOUND),("/api/v1/notes",StatusCode::UNAUTHORIZED)] {
        let r=app.clone().oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(r.status(),status);
    }
    let r=app.oneshot(Request::builder().method("HEAD").uri("/openapi.json").body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(r.status(),StatusCode::OK);
    assert!(to_bytes(r.into_body(),1024).await.unwrap().is_empty());
}
