pub mod authentication;
pub mod authorization;
pub mod config;
pub mod database;
pub mod storage;
mod accounts;
mod api_docs;

use axum::{
    Extension, Json, Router,
    extract::{Request, State},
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

#[derive(Clone, Default)]
struct AppState {
    pool: Option<sqlx::PgPool>,
    identity: Option<authentication::SharedProvider>,
    storage: Option<storage::SharedStorage>,
}

async fn ready(State(state): State<AppState>, Extension(id): Extension<RequestId>) -> Response {
    if let Some(pool) = state.pool {
        if database::schema_ready(&pool).await {
            if let Some(provider) = state.identity {
                if provider.ready().await {
                    if state.storage.as_ref().is_some_and(|s| !s.usable()) {
                        return error(StatusCode::SERVICE_UNAVAILABLE,"STORAGE_NOT_READY","Attachment storage unavailable.",id);
                    }
                    return Json(serde_json::json!({"status":"ready"})).into_response();
                }
            }
            return error(StatusCode::SERVICE_UNAVAILABLE, "IDENTITY_NOT_READY", "Identity provider is unavailable.", id);
        }
    }
    error(StatusCode::SERVICE_UNAVAILABLE, "DATABASE_NOT_READY", "Database or required schema is unavailable.", id)
}

async fn require_actor(State(state): State<AppState>, mut request: Request, next: Next) -> Response {
    use authentication::Failure;
    let id = *request.extensions().get::<RequestId>().expect("request context layer");
    let bearer = {
        let all = request.headers().get_all(header::AUTHORIZATION);
        let mut values = all.iter();
        let value = values.next().and_then(|v| v.to_str().ok());
        if values.next().is_some() { None } else {
            value.and_then(|v| v.split_once(' ')).filter(|(scheme, token)| scheme.eq_ignore_ascii_case("Bearer") && !token.is_empty() && !token.bytes().any(|b| b.is_ascii_whitespace())).map(|(_, token)| token)
        }
    };
    let result = match (bearer, state.identity) {
        (None, _) => Err(Failure::Invalid),
        (Some(_), None) => Err(Failure::Unavailable),
        (Some(token), Some(provider)) => provider.authenticate(token).await,
    };
    match result {
        Ok(actor) => { request.extensions_mut().insert(actor); next.run(request).await }
        Err(Failure::Invalid) => {
            let mut response = error(StatusCode::UNAUTHORIZED, "INVALID_ACCESS_TOKEN", "A valid access token is required.", id);
            response.headers_mut().insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
            response
        }
        Err(Failure::Scope) => {
            let mut response = error(StatusCode::FORBIDDEN, "INSUFFICIENT_SCOPE", "Required access scope is missing.", id);
            response.headers_mut().insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer error=\"insufficient_scope\""));
            response
        }
        Err(Failure::Unavailable) => error(StatusCode::SERVICE_UNAVAILABLE, "IDENTITY_NOT_READY", "Identity provider is unavailable.", id),
    }
}

async fn identity_probe(State(state): State<AppState>, Extension(actor): Extension<authentication::Actor>, Extension(id): Extension<RequestId>) -> Response {
    // The identity-only probe remains available without a DB for isolated OIDC tests.
    if state.pool.is_some() {
        if let Err(response) = accounts::provision_probe(&state, &actor, id).await { return response; }
    }
    Json(actor).into_response()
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
    router_with_database(None)
}

pub fn router_with_database(pool: Option<sqlx::PgPool>) -> Router {
    router_with_services(pool, None)
}

pub fn router_with_services(pool: Option<sqlx::PgPool>, identity: Option<authentication::SharedProvider>) -> Router {
    router_with_storage(pool,identity,None)
}
pub fn router_with_storage(pool: Option<sqlx::PgPool>, identity: Option<authentication::SharedProvider>, storage: Option<storage::SharedStorage>) -> Router {
    router_with_options(pool, identity, storage, false)
}

pub fn router_with_options(pool: Option<sqlx::PgPool>, identity: Option<authentication::SharedProvider>, storage: Option<storage::SharedStorage>, docs_enabled: bool) -> Router {
    let state = AppState { pool, identity, storage };
    let public = if docs_enabled { api_docs::routes() } else { Router::new() };
    Router::new().merge(public)
        .route("/health/live", get(live))
        .route("/health/ready", get(ready))
        .merge(Router::new().route("/api/v1/identity", get(identity_probe)).merge(accounts::routes()).route_layer(middleware::from_fn_with_state(state.clone(), require_actor)))
        .fallback(not_found)
        .method_not_allowed_fallback(method_not_allowed)
        .layer(middleware::from_fn(request_context))
        .with_state(state)
}
