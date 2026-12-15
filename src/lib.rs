pub mod config;

use axum::{
    Extension, Json, Router,
    extract::Request,
    http::{HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
};
use serde::Serialize;
use std::time::Instant;
use uuid::Uuid;

#[derive(Clone, Copy)]
struct RequestId(Uuid);

#[derive(Serialize)]
struct LiveResponse {
    status: &'static str,
}

#[derive(Serialize)]
struct ErrorEnvelope {
    error: ErrorBody,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ErrorBody {
    code: &'static str,
    message: &'static str,
    request_id: String,
}

fn error(status: StatusCode, code: &'static str, message: &'static str, id: RequestId) -> Response {
    (
        status,
        Json(ErrorEnvelope {
            error: ErrorBody {
                code,
                message,
                request_id: id.0.to_string(),
            },
        }),
    )
        .into_response()
}

async fn live() -> Json<LiveResponse> {
    Json(LiveResponse { status: "live" })
}

// The foundation cannot process application traffic: DB/schema and OIDC are absent.
// NOTE-02/03 replace this provisional check with actual dependency probes.
async fn ready(Extension(id): Extension<RequestId>) -> Response {
    error(
        StatusCode::SERVICE_UNAVAILABLE,
        "NOT_READY",
        "Required application dependencies are not initialized.",
        id,
    )
}

async fn not_found(Extension(id): Extension<RequestId>) -> Response {
    error(StatusCode::NOT_FOUND, "NOT_FOUND", "Resource not found.", id)
}

async fn method_not_allowed(Extension(id): Extension<RequestId>) -> Response {
    error(
        StatusCode::METHOD_NOT_ALLOWED,
        "METHOD_NOT_ALLOWED",
        "Method not allowed.",
        id,
    )
}

async fn request_context(mut request: Request, next: Next) -> Response {
    let id = RequestId(Uuid::new_v4());
    // Never trust a client-supplied correlation ID or log arbitrary URLs, headers, bodies or query strings.
    let start = Instant::now();
    request.extensions_mut().insert(id);
    let mut response = next.run(request).await;
    response.headers_mut().insert(
        "x-request-id",
        HeaderValue::from_str(&id.0.to_string()).expect("UUID is a valid header"),
    );
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response.headers_mut().insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    tracing::info!(request_id = %id.0, status = response.status().as_u16(), elapsed_ms = start.elapsed().as_millis() as u64, "request completed");
    response
}

pub fn router() -> Router {
    Router::new()
        .route("/health/live", get(live))
        .route("/health/ready", get(ready))
        .fallback(not_found)
        .method_not_allowed_fallback(method_not_allowed)
        .layer(middleware::from_fn(request_context))
}
