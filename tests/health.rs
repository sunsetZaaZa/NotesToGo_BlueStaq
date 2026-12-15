use axum::{body::{Body, to_bytes}, http::{Request, StatusCode}};
use notes_service::router;
use serde_json::Value;
use tower::ServiceExt;

async fn request(method: &str, path: &str) -> (StatusCode, String, Value) {
    let response = router().oneshot(Request::builder().method(method).uri(path)
        .header("x-request-id", "untrusted-input").body(Body::empty()).unwrap()).await.unwrap();
    let status = response.status();
    let id = response.headers()["x-request-id"].to_str().unwrap().to_owned();
    assert!(uuid::Uuid::parse_str(&id).is_ok());
    assert_eq!(response.headers()["cache-control"], "no-store");
    assert_eq!(response.headers()["x-content-type-options"], "nosniff");
    let bytes = to_bytes(response.into_body(), 4096).await.unwrap();
    (status, id, serde_json::from_slice(&bytes).unwrap())
}

#[tokio::test]
async fn liveness_and_unique_ids() {
    let (status, id, body) = request("GET", "/health/live").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, serde_json::json!({"status":"live"}));
    let (_, second, _) = request("GET", "/health/live").await;
    assert_ne!(id, second);
}

#[tokio::test]
async fn readiness_fails_closed() {
    let (status, id, body) = request("GET", "/health/ready").await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["error"]["code"], "DATABASE_NOT_READY");
    assert_eq!(body["error"]["requestId"], id);
}

#[tokio::test]
async fn errors_are_redacted() {
    for (method, path, expected, code) in [
        ("GET", "/private-secret?token=secret", StatusCode::NOT_FOUND, "NOT_FOUND"),
        ("POST", "/health/live", StatusCode::METHOD_NOT_ALLOWED, "METHOD_NOT_ALLOWED"),
    ] {
        let (status, id, body) = request(method, path).await;
        assert_eq!(status, expected);
        assert_eq!(body["error"]["code"], code);
        assert_eq!(body["error"]["requestId"], id);
        assert!(!body.to_string().contains("secret"));
    }
}
