//! Optional same-origin documentation. No CDN, external validator or saved tokens.
use super::{AppState, RequestId, error};
use axum::{
    Extension, Router, extract::Path, http::{StatusCode, HeaderValue, header},
    response::{IntoResponse, Response}, routing::get,
};
use std::sync::Arc;

const SPEC: &str = include_str!("../docs/openapi.json");
const PAGE: &str = r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Notes Service API</title><link rel="stylesheet" href="/docs/swagger-ui.css"></head><body><div id="swagger-ui"></div><script src="/docs/swagger-ui-bundle.js"></script><script src="/docs/init.js"></script></body></html>"#;
const INIT: &str = r#"window.onload = () => {
  SwaggerUIBundle({url: '/openapi.json', dom_id: '#swagger-ui',
    layout: 'BaseLayout', presets: [SwaggerUIBundle.presets.apis],
    validatorUrl: null, persistAuthorization: false, queryConfigEnabled: false,
    withCredentials: false, tryItOutEnabled: false, displayOperationId: true});
};"#;

fn secured(mut response: Response) -> Response {
    response.headers_mut().insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static(
        "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self' data:; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"));
    response.headers_mut().insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    response
}
async fn spec() -> Response {
    secured(([(header::CONTENT_TYPE, "application/json")], SPEC).into_response())
}
async fn page() -> Response {
    secured(([(header::CONTENT_TYPE, "text/html; charset=utf-8")], PAGE).into_response())
}
async fn asset(Path(name): Path<String>, Extension(id): Extension<RequestId>) -> Response {
    if name == "init.js" {
        return secured(([(header::CONTENT_TYPE, "application/javascript")], INIT).into_response());
    }
    // Only the two assets referenced by the fixed document may be served.
    if !matches!(name.as_str(), "swagger-ui-bundle.js" | "swagger-ui.css") {
        return error(StatusCode::NOT_FOUND, "NOT_FOUND", "Resource not found.", id);
    }
    match utoipa_swagger_ui::serve(&name, Arc::new(utoipa_swagger_ui::Config::from("/openapi.json"))) {
        Ok(Some(file)) => secured(([(header::CONTENT_TYPE, file.content_type)], file.bytes.to_vec()).into_response()),
        _ => error(StatusCode::SERVICE_UNAVAILABLE, "DOCS_UNAVAILABLE", "Documentation asset unavailable.", id),
    }
}

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/openapi.json", get(spec))
        .route("/docs", get(page))
        .route("/docs/", get(page))
        .route("/docs/{asset}", get(asset))
}
