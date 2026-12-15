//! Attachment upload is staged outside the ACL transaction. Publication rechecks
//! current actor, version and permission after the immutable file is durable.
use super::*;
use crate::storage::{MAX_BYTES,SharedStorage};
use axum::{body::Body, extract::Multipart, http::{header,HeaderValue}};
use tokio_util::io::ReaderStream;

const STORAGE:Fault=Fault(Status::SERVICE_UNAVAILABLE,"STORAGE_NOT_READY","Attachment storage unavailable.",None);
const LARGE:Fault=Fault(Status::PAYLOAD_TOO_LARGE,"ATTACHMENT_TOO_LARGE","Attachment exceeds size limit.",None);
const BUSY:Fault=Fault(Status::TOO_MANY_REQUESTS,"UPLOAD_BUSY","Too many concurrent uploads.",None);
const TIMEOUT:Fault=Fault(Status::REQUEST_TIMEOUT,"UPLOAD_TIMEOUT","Upload did not finish in time.",None);
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(super) struct Version {expected_version:i64}
fn store(state:&AppState)->Result<SharedStorage>{state.storage.clone().ok_or(STORAGE)}
fn filename(name:&str)->Result<String>{
    if name.trim().is_empty()||name.chars().count()>255||name.chars().any(|c|c.is_control()||matches!(c,'/'|'\\'))||matches!(name,"."|"..") {return Err(BAD);}
    Ok(name.to_owned())
}
fn disposition(name:&str)->String {
    let encoded:String=name.as_bytes().iter().map(|b|if b.is_ascii_alphanumeric()||b"-._~".contains(b){char::from(*b).to_string()}else{format!("%{b:02X}")}).collect();
    format!("attachment; filename=\"download\"; filename*=UTF-8''{encoded}")
}
fn multipart_fault(e:axum::extract::multipart::MultipartError)->Fault {if e.status()==Status::PAYLOAD_TOO_LARGE{LARGE}else{BAD}}

pub(super) async fn upload(State(state):State<AppState>,Extension(actor):Extension<Actor>,Extension(id):Extension<RequestId>,p:std::result::Result<Path<Uuid>,PathRejection>,q:std::result::Result<Query<Version>,QueryRejection>,multipart:std::result::Result<Multipart,axum::extract::multipart::MultipartRejection>)->Response {
    let result:Result<Value>=async {
        let target=path(p)?;let expected=query(q)?.expected_version;let storage=store(&state)?;
        let mut multipart=multipart.map_err(|_|BAD)?;
        // Authorize before reading any file bytes. Do not hold the ACL lock during upload.
        let mut s=Session::start(&state,&actor,id).await?;
        sqlx::query("SELECT public.attachment_preflight($1,$2)").bind(target).bind(expected).execute(&mut *s.tx).await.map_err(collections::mutation_error)?;
        s.tx.commit().await?;
        let _slot=storage.uploads.try_acquire().map_err(|_|BUSY)?;
        let (mut stage,name)=tokio::time::timeout(std::time::Duration::from_secs(120),async {
            let mut field=multipart.next_field().await.map_err(multipart_fault)?.ok_or(BAD)?;
            if field.name()!=Some("file"){return Err(BAD);}
            let name=filename(field.file_name().ok_or(BAD)?)?;
            let mut stage=storage.stage().await.map_err(|_|STORAGE)?;
            while let Some(chunk)=field.chunk().await.map_err(multipart_fault)? {
                if stage.size.saturating_add(chunk.len() as u64)>MAX_BYTES {return Err(LARGE);}
                stage.append(&chunk).await.map_err(|_|STORAGE)?;
            }
            drop(field);
            if multipart.next_field().await.map_err(multipart_fault)?.is_some(){return Err(BAD);}
            Ok((stage,name))
        }).await.map_err(|_|TIMEOUT)??;
        let _gate=storage.publish_gate.lock().await;
        let mut s=Session::start(&state,&actor,id).await?;
        let attachment:Uuid=sqlx::query_scalar("SELECT public.attachment_stage($1,$2,$3,$4,$5,$6)")
            .bind(target).bind(expected).bind(stage.key).bind(name).bind(stage.size as i64).bind(stage.digest())
            .fetch_one(&mut *s.tx).await.map_err(collections::mutation_error)?;
        s.tx.commit().await?;
        // Any failure after reservation leaves a hidden staged row. The worker
        // retires it and its object after the bounded abandonment interval.
        storage.publish(&mut stage).await.map_err(|_|STORAGE)?;
        let mut s=Session::start(&state,&actor,id).await?;
        let response:Value=sqlx::query_scalar("SELECT public.attachment_publish($1,$2,$3,$4)")
            .bind(target).bind(expected).bind(attachment).bind(id.0).fetch_one(&mut *s.tx).await.map_err(collections::mutation_error)?;
        s.tx.commit().await?;Ok(response)
    }.await;
    match result{Ok(v)=>(Status::CREATED,Json(v)).into_response(),Err(e)=>e.response(id)}
}
async fn read(s:&mut Session<'_>,target:Uuid)->Result<(Value,Uuid,i64,Vec<u8>)>{
    sqlx::query_as("SELECT metadata,object_key,bytes,sha256 FROM public.attachment_read($1)")
        .bind(target).fetch_optional(&mut *s.tx).await?.ok_or(MISSING)
}
endpoint!(list,s,p:std::result::Result<Path<Uuid>,PathRejection>,q:std::result::Result<Query<Page>,QueryRejection>;{
    let target=path(p)?;let q=query(q)?;let n=q.size()?;
    let rows:Vec<Value>=sqlx::query_scalar("SELECT public.attachment_list($1,$2,$3)").bind(target).bind(q.after).bind((n+1) as i32)
        .fetch_all(&mut *s.tx).await.map_err(collections::mutation_error)?;
    ok(paginated(rows,n,"id"))
});
endpoint!(metadata,s,p:std::result::Result<Path<Uuid>,PathRejection>;{ok(read(&mut s,path(p)?).await?.0)});
endpoint!(remove,s,p:std::result::Result<Path<Uuid>,PathRejection>,q:std::result::Result<Query<Version>,QueryRejection>;{
    sqlx::query("SELECT public.attachment_remove($1,$2,$3)").bind(path(p)?).bind(query(q)?.expected_version).bind(s.id.0)
        .execute(&mut *s.tx).await.map_err(collections::mutation_error)?;empty()
});
pub(super) async fn download(State(state):State<AppState>,Extension(actor):Extension<Actor>,Extension(id):Extension<RequestId>,p:std::result::Result<Path<Uuid>,PathRejection>)->Response {
    let result:Result<Response>=async {
        let target=path(p)?;let storage=store(&state)?;
        let _gate=storage.publish_gate.lock().await;
        let mut s=Session::start(&state,&actor,id).await?;
        let (meta,key,size,hash)=read(&mut s,target).await?;
        s.tx.commit().await?;
        // Authorize at opening; cleanup cannot remove the object until it is
        // opened. No DB transaction remains held during hashing or streaming.
        let file=storage.open_verified(key,size,&hash).await.map_err(|_|STORAGE)?;
        let name=meta["name"].as_str().ok_or(STORAGE)?;
        let mut response=Body::from_stream(ReaderStream::new(file)).into_response();
        response.headers_mut().insert(header::CONTENT_TYPE,HeaderValue::from_static("application/octet-stream"));
        response.headers_mut().insert(header::CONTENT_LENGTH,HeaderValue::from_str(&size.to_string()).map_err(|_|STORAGE)?);
        response.headers_mut().insert(header::CONTENT_DISPOSITION,HeaderValue::from_str(&disposition(name)).map_err(|_|STORAGE)?);
        Ok(response)
    }.await;
    match result{Ok(v)=>v,Err(e)=>e.response(id)}
}
#[cfg(test)]
mod tests {use super::*;#[test]fn filenames(){assert!(filename("../x").is_err());assert!(filename("a\\b").is_err());assert!(filename("a\r\nb").is_err());assert!(filename("測試.txt").is_ok());assert!(disposition("\"測試.txt").contains("%22"));}}
