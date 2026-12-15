//! Application administration. Identity credentials and login remain with Rauthy.
//! All operations use the same ACL transaction lock; no resource authorization is implied.

use super::{AppState, RequestId, error};
use crate::{authentication::Actor, database::begin_acl};
use axum::{Router, Json, Extension, extract::{State, Path, Query, rejection::{JsonRejection, QueryRejection, PathRejection}}, http::StatusCode as Status, response::{Response, IntoResponse}, routing::{get, post, delete, patch}};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

type Result<T> = std::result::Result<T, Fault>;
#[derive(Clone, Copy, Debug)]
struct Fault(Status, &'static str, &'static str, Option<(i64,i64)>);
const BAD: Fault = Fault(Status::BAD_REQUEST, "INVALID_INPUT", "Invalid request parameters.",None);
const MISSING: Fault = Fault(Status::NOT_FOUND, "NOT_FOUND", "Resource not found.",None);
const DENIED: Fault = Fault(Status::FORBIDDEN, "FORBIDDEN", "Operation not permitted.",None);
const CONFLICT: Fault = Fault(Status::CONFLICT, "VERSION_CONFLICT", "Resource has changed; retrieve its current version.",None);
const UNAVAILABLE: Fault = Fault(Status::SERVICE_UNAVAILABLE, "DATABASE_NOT_READY", "Application database operation unavailable.",None);
const INVALID_INVITE: Fault = Fault(Status::NOT_FOUND, "INVITATION_INVALID", "Invitation unavailable or invalid for this identity.",None);
impl Fault {
    fn response(self,id:RequestId)->Response {
        let Self(status,code,message,versions)=self;
        if let Some((expected,current))=versions {
            return (status,Json(json!({"error":{"code":code,"message":message,"requestId":id.0,"expectedVersion":expected,"currentVersion":current}}))).into_response();
        }
        error(status,code,message,id)
    }
}
impl From<sqlx::Error> for Fault {
    fn from(_: sqlx::Error) -> Self { UNAVAILABLE }
}
fn body<T>(value: std::result::Result<Json<T>, JsonRejection>) -> Result<T> {
    value.map(|Json(v)|v).map_err(|e|if e.status()==Status::PAYLOAD_TOO_LARGE {Fault(Status::PAYLOAD_TOO_LARGE,"REQUEST_TOO_LARGE","Request body exceeds the size limit.",None)}else{BAD})
}
fn path<T>(value: std::result::Result<Path<T>, PathRejection>) -> Result<T> {
    value.map(|Path(v)|v).map_err(|_|BAD)
}
fn query<T>(value: std::result::Result<Query<T>, QueryRejection>) -> Result<T> {
    value.map(|Query(v)|v).map_err(|_|BAD)
}
fn text(value: String, max: usize, nonempty: bool) -> Result<String> {
    if value.chars().count() > max || value.contains('\0') || (nonempty && value.trim().is_empty()) { Err(BAD) } else { Ok(value) }
}
fn role(value: &str) -> Result<&str> { if matches!(value,"admin"|"member") { Ok(value) } else { Err(BAD) } }
fn can_manage(actor: &str, target: &str) -> bool { actor == "owner" && target != "owner" || actor == "admin" && target == "member" }
fn version(actual: i64, expected: i64) -> Result<()> { if expected < 1 {Err(BAD)} else if actual != expected {Err(CONFLICT)} else {Ok(())} }
#[derive(Deserialize, Default)]
#[serde(rename_all="camelCase", deny_unknown_fields)]
struct Page { after: Option<Uuid>, limit: Option<i64> }
impl Page {
    fn size(&self) -> Result<i64> { let n=self.limit.unwrap_or(50); if (1..=100).contains(&n) {Ok(n)} else {Err(BAD)} }
}
fn paginated(mut rows: Vec<Value>, n: i64, key: &str) -> Value {
    let more = rows.len() > n as usize;
    if more { rows.truncate(n as usize); }
    let next = if more { rows.last().and_then(|v|v.get(key)).cloned() } else { None };
    json!({"items":rows,"nextAfter":next})
}
struct Session<'a> { tx: Transaction<'a,Postgres>, user: Uuid, id: RequestId, email: Option<String> }
impl<'a> Session<'a> {
    async fn start(state: &'a AppState, actor: &Actor, id: RequestId) -> Result<Self> {
        let pool = state.pool.as_ref().ok_or(UNAVAILABLE)?;
        // Provisioning can write; use the exclusive lock from the first statement, no lock upgrades.
        let mut tx = begin_acl(pool,true).await?;
        let inserted = sqlx::query_scalar::<_,Uuid>("INSERT INTO public.users(issuer,subject) VALUES($1,$2) ON CONFLICT(issuer,subject) DO NOTHING RETURNING id")
            .bind(&actor.issuer).bind(&actor.subject).fetch_optional(&mut *tx).await?;
        let (user,enabled): (Uuid,bool) = sqlx::query_as("SELECT id,enabled FROM public.users WHERE issuer=$1 AND subject=$2")
            .bind(&actor.issuer).bind(&actor.subject).fetch_one(&mut *tx).await?;
        if !enabled { return Err(DENIED); }
        crate::database::bind_actor(&mut tx,user).await?;
        let mut session=Self{tx,user,id,email:actor.verified_email.clone()};
        if inserted.is_some() { session.audit("user.provision",user,json!({})).await?; }
        Ok(session)
    }
    async fn audit(&mut self, action: &str, resource: Uuid, metadata: Value) -> Result<()> {
        sqlx::query("INSERT INTO public.audit_events(actor_id,action,resource_id,metadata,correlation_id) VALUES($1,$2,$3,$4,$5)")
            .bind(self.user).bind(action).bind(resource).bind(metadata).bind(self.id.0).execute(&mut *self.tx).await?;
        Ok(())
    }
    async fn member(&mut self, team: Uuid) -> Result<(String,i64)> {
        sqlx::query_as("SELECT m.role,t.version FROM public.team_members m JOIN public.teams t ON t.id=m.team_id WHERE m.team_id=$1 AND m.user_id=$2")
            .bind(team).bind(self.user).fetch_optional(&mut *self.tx).await?.ok_or(MISSING)
    }
    async fn target_role(&mut self, team:Uuid, user:Uuid) -> Result<String> {
        sqlx::query_scalar("SELECT role FROM public.team_members WHERE team_id=$1 AND user_id=$2").bind(team).bind(user).fetch_optional(&mut *self.tx).await?.ok_or(MISSING)
    }
    async fn bump(&mut self, team:Uuid) -> Result<()> {
        sqlx::query("UPDATE public.teams SET version=version+1,updated_at=now() WHERE id=$1").bind(team).execute(&mut *self.tx).await?; Ok(())
    }
    async fn team(&mut self, team:Uuid) -> Result<Value> {
        sqlx::query_scalar("SELECT jsonb_build_object('id',t.id,'name',t.name,'description',t.description,'ownerId',t.owner_id,'version',t.version,'role',m.role) FROM public.teams t JOIN public.team_members m ON m.team_id=t.id WHERE t.id=$1 AND m.user_id=$2").bind(team).bind(self.user).fetch_optional(&mut *self.tx).await?.ok_or(MISSING)
    }
}
// All successful writes, provisioning and audit entries commit together; error paths roll back.
macro_rules! endpoint {
    ($name:ident, $s:ident, $($arg:ident : $ty:ty),* ; $code:block) => {
        pub(super) async fn $name(State(state): State<AppState>, Extension(actor): Extension<Actor>, Extension(id): Extension<RequestId>, $($arg:$ty),*) -> Response {
            let result: Result<(Status,Value)> = async {
                let mut $s = Session::start(&state,&actor,id).await?;
                let output: (Status,Value) = (async $code).await?;
                $s.tx.commit().await?;
                Ok(output)
            }.await;
            match result {
                Ok((Status::NO_CONTENT,_)) => Status::NO_CONTENT.into_response(),
                Ok((status,value)) => (status,Json(value)).into_response(),
                Err(fault) => fault.response(id),
            }
        }
    };
}
mod profiles;
mod teams;
mod invitations;
mod collections;
mod note_content;
mod notes;
mod revisions;
mod shares;
mod organization;
mod search;
mod attachments;
fn ok(value:Value) -> Result<(Status,Value)> { Ok((Status::OK,value)) }
fn created(value:Value) -> Result<(Status,Value)> { Ok((Status::CREATED,value)) }
fn empty() -> Result<(Status,Value)> { Ok((Status::NO_CONTENT,Value::Null)) }

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/notes/{id}/attachments",get(attachments::list).post(attachments::upload).layer(axum::extract::DefaultBodyLimit::max(26*1024*1024)))
        .route("/api/v1/attachments/{id}",get(attachments::metadata).delete(attachments::remove))
        .route("/api/v1/attachments/{id}/content",get(attachments::download))
        .route("/api/v1/search",get(search::search))
        .route("/api/v1/notes",get(search::notes).post(notes::create).layer(axum::extract::DefaultBodyLimit::max(3*1024*1024)))
        .route("/api/v1/notes/{id}",get(notes::get_note).patch(notes::update).delete(notes::remove).layer(axum::extract::DefaultBodyLimit::max(3*1024*1024)))
        .route("/api/v1/notes/{id}/move",post(notes::move_note))
        .route("/api/v1/notes/{id}/restore",post(notes::restore))
        .route("/api/v1/notes/{id}/revisions",get(revisions::list))
        .route("/api/v1/notes/{id}/revisions/compare",get(revisions::compare))
        .route("/api/v1/notes/{id}/revisions/{version}",get(revisions::get_revision))
        .route("/api/v1/notes/{id}/revisions/{version}/restore",post(revisions::restore))
        .route("/api/v1/collections",get(search::collections).post(collections::create))
        .route("/api/v1/collections/{id}",get(collections::get_collection).patch(collections::update).delete(collections::remove))
        .route("/api/v1/collections/{id}/children",get(search::children))
        .route("/api/v1/collections/{id}/notes",get(search::collection_notes))
        .route("/api/v1/collections/{id}/move",post(collections::move_collection))
        .route("/api/v1/collections/{id}/archive",post(collections::archive))
        .route("/api/v1/collections/{id}/unarchive",post(collections::unarchive))
        .route("/api/v1/collections/{id}/restore",post(collections::restore))
        .route("/api/v1/notes/{id}/shares",get(shares::list_note).post(shares::create_note))
        .route("/api/v1/collections/{id}/shares",get(shares::list_collection).post(shares::create_collection))
        .route("/api/v1/shares/{id}",get(shares::get_share).patch(shares::replace).delete(shares::revoke))
        .route("/api/v1/shares/{id}/recipients",get(shares::recipients).post(shares::add))
        .route("/api/v1/shares/{id}/recipients/{userId}",patch(shares::edit).delete(shares::remove))
        .route("/api/v1/shares/{id}/grants/{grantId}/leave",delete(shares::leave))
        .route("/api/v1/shares/{id}/history",get(shares::history))
        .route("/api/v1/shared-with-me",get(shares::incoming))
        .route("/api/v1/shared-by-me",get(shares::outgoing))
        .route("/api/v1/tags",get(organization::list_tags).post(organization::create_tag))
        .route("/api/v1/tags/{id}",patch(organization::update_tag).delete(organization::delete_tag))
        .route("/api/v1/notes/{id}/tags",get(organization::note_tags).post(organization::assign_tag))
        .route("/api/v1/notes/{id}/tags/{tagId}",delete(organization::remove_tag))
        .route("/api/v1/notes/{id}/favorite",axum::routing::put(organization::note_favorite).delete(organization::note_unfavorite))
        .route("/api/v1/notes/{id}/pin",axum::routing::put(organization::note_pin).delete(organization::note_unpin))
        .route("/api/v1/collections/{id}/favorite",axum::routing::put(organization::collection_favorite).delete(organization::collection_unfavorite))
        .route("/api/v1/collections/{id}/pin",axum::routing::put(organization::collection_pin).delete(organization::collection_unpin))
        .route("/api/v1/favorites",get(organization::favorites))
        .route("/api/v1/pins",get(organization::pins))
        .route("/api/v1/notes/{id}/archive",post(organization::archive_note))
        .route("/api/v1/notes/{id}/unarchive",post(organization::unarchive_note))
        .route("/api/v1/notes/{id}/duplicate",post(organization::duplicate_note))
        .route("/api/v1/collections/{id}/duplicate",post(organization::duplicate_collection))
        .route("/api/v1/trash",get(organization::trash))
        .route("/api/v1/trash/{id}",delete(organization::purge))
        .route("/api/v1/users/me",get(profiles::me).patch(profiles::update))
        .route("/api/v1/users/directory",get(profiles::directory))
        .route("/api/v1/teams",get(teams::list).post(teams::create))
        .route("/api/v1/teams/{id}",get(teams::get_team).patch(teams::update).delete(teams::remove))
        .route("/api/v1/teams/{id}/members",get(teams::members))
        .route("/api/v1/teams/{id}/members/{userId}",patch(teams::change_role).delete(teams::remove_member))
        .route("/api/v1/teams/{id}/transfer-ownership",post(teams::transfer))
        .route("/api/v1/teams/{id}/invitations",get(invitations::list).post(invitations::create))
        .route("/api/v1/teams/{id}/invitations/{inviteId}",delete(invitations::revoke))
        .route("/api/v1/team-invitations/accept",post(invitations::accept))
}

/// With a configured DB the identity probe also provisions and checks the local enabled flag.
pub(super) async fn provision_probe(state:&AppState, actor:&Actor, id:RequestId)->std::result::Result<(),Response> {
    let result:Result<()> = async { let session=Session::start(state,actor,id).await?; session.tx.commit().await?; Ok(()) }.await;
    result.map_err(|fault|fault.response(id))
}
