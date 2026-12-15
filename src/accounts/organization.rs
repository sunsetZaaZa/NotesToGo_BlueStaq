//! Organization and lifecycle, behind the same authenticated ACL transaction.
use super::*;

fn mutation_error(e:sqlx::Error)->Fault {
    match e.as_database_error().and_then(|d|d.code()).as_deref() {
        Some("P0410")=>Fault(Status::CONFLICT,"TAG_EXISTS","A tag with that label already exists.",None),
        Some("P0423")=>Fault(Status::UNPROCESSABLE_ENTITY,"ATTACHMENTS_UNSUPPORTED","Attachment-bearing resources cannot be duplicated or purged until attachment storage is available.",None),
        _=>collections::mutation_error(e),
    }
}
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(super) struct Label {label:String}
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(super) struct Assign {tag_id:Uuid,expected_version:i64}
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(super) struct Version {expected_version:i64}
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(super) struct DuplicateNote {expected_version:i64,destination_collection_id:Option<Uuid>,#[serde(default)] confirm_exposure:bool}
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(super) struct DuplicateCollection {expected_version:i64,destination_parent_id:Option<Uuid>,#[serde(default)] confirm_exposure:bool}
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(super) struct TrashPage {#[serde(rename="type")] kind:Option<String>,after:Option<Uuid>,limit:Option<i64>}
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(super) struct Purge {expected_version:i64,confirm:bool}
async fn tag_list(s:&mut Session<'_>,target:Option<Uuid>,p:Page)->Result<Value> {
    let n=p.size()?;
    let rows=sqlx::query_scalar("SELECT public.tag_list($1,$2,$3)").bind(target).bind(p.after).bind((n+1) as i32).fetch_all(&mut *s.tx).await.map_err(mutation_error)?;
    Ok(paginated(rows,n,"id"))
}
async fn tag_mutate(s:&mut Session<'_>,op:&str,target:Option<Uuid>,label:Option<String>)->Result<Value> {
    let label=label.map(|x|text(x,128,true)).transpose()?;
    sqlx::query_scalar("SELECT public.tag_mutate($1,$2,$3,$4)").bind(op).bind(target).bind(label).bind(s.id.0).fetch_one(&mut *s.tx).await.map_err(mutation_error)
}
endpoint!(list_tags,s,q:std::result::Result<Query<Page>,QueryRejection>;{ok(tag_list(&mut s,None,query(q)?).await?)});
endpoint!(note_tags,s,p:std::result::Result<Path<Uuid>,PathRejection>,q:std::result::Result<Query<Page>,QueryRejection>;{ok(tag_list(&mut s,Some(path(p)?),query(q)?).await?)});
endpoint!(create_tag,s,b:std::result::Result<Json<Label>,JsonRejection>;{created(tag_mutate(&mut s,"create",None,Some(body(b)?.label)).await?)});
endpoint!(update_tag,s,p:std::result::Result<Path<Uuid>,PathRejection>,b:std::result::Result<Json<Label>,JsonRejection>;{ok(tag_mutate(&mut s,"update",Some(path(p)?),Some(body(b)?.label)).await?)});
endpoint!(delete_tag,s,p:std::result::Result<Path<Uuid>,PathRejection>;{tag_mutate(&mut s,"delete",Some(path(p)?),None).await?;empty()});
async fn change_tag(s:&mut Session<'_>,target:Uuid,tag:Uuid,version:i64,attach:bool)->Result<Value> {
    sqlx::query("SELECT public.note_tag_mutate($1,$2,$3,$4,$5)").bind(target).bind(tag).bind(version).bind(attach).bind(s.id.0).execute(&mut *s.tx).await.map_err(mutation_error)?;
    notes::get_one(s,target).await
}
endpoint!(assign_tag,s,p:std::result::Result<Path<Uuid>,PathRejection>,b:std::result::Result<Json<Assign>,JsonRejection>;{let b=body(b)?;ok(change_tag(&mut s,path(p)?,b.tag_id,b.expected_version,true).await?)});
endpoint!(remove_tag,s,p:std::result::Result<Path<(Uuid,Uuid)>,PathRejection>,q:std::result::Result<Query<Version>,QueryRejection>;{let (target,tag)=path(p)?;ok(change_tag(&mut s,target,tag,query(q)?.expected_version,false).await?)});
async fn preference(s:&mut Session<'_>,target:Uuid,kind:&str,flag:&str,enabled:bool)->Result<(Status,Value)> {
    sqlx::query("SELECT public.preference_set($1,$2,$3,$4,$5)").bind(target).bind(kind).bind(flag).bind(enabled).bind(s.id.0).execute(&mut *s.tx).await.map_err(mutation_error)?;empty()
}
macro_rules! preference_endpoint {($name:ident,$kind:literal,$flag:literal,$enabled:literal)=>{
    endpoint!($name,s,p:std::result::Result<Path<Uuid>,PathRejection>;{preference(&mut s,path(p)?,$kind,$flag,$enabled).await});
};}
preference_endpoint!(note_favorite,"note","favorite",true);
preference_endpoint!(note_unfavorite,"note","favorite",false);
preference_endpoint!(note_pin,"note","pin",true);
preference_endpoint!(note_unpin,"note","pin",false);
preference_endpoint!(collection_favorite,"collection","favorite",true);
preference_endpoint!(collection_unfavorite,"collection","favorite",false);
preference_endpoint!(collection_pin,"collection","pin",true);
preference_endpoint!(collection_unpin,"collection","pin",false);
async fn preference_list(s:&mut Session<'_>,flag:&str,p:Page)->Result<Value> {
    let n=p.size()?;let rows=sqlx::query_scalar("SELECT public.preference_list($1,$2,$3)").bind(flag).bind(p.after).bind((n+1) as i32).fetch_all(&mut *s.tx).await.map_err(mutation_error)?;Ok(paginated(rows,n,"id"))
}
endpoint!(favorites,s,q:std::result::Result<Query<Page>,QueryRejection>;{ok(preference_list(&mut s,"favorite",query(q)?).await?)});
endpoint!(pins,s,q:std::result::Result<Query<Page>,QueryRejection>;{ok(preference_list(&mut s,"pin",query(q)?).await?)});
async fn archive(s:&mut Session<'_>,target:Uuid,version:i64,enabled:bool)->Result<Value> {
    sqlx::query("SELECT public.note_archive($1,$2,$3,$4)").bind(target).bind(version).bind(enabled).bind(s.id.0).execute(&mut *s.tx).await.map_err(mutation_error)?;notes::get_one(s,target).await
}
endpoint!(archive_note,s,p:std::result::Result<Path<Uuid>,PathRejection>,b:std::result::Result<Json<Version>,JsonRejection>;{ok(archive(&mut s,path(p)?,body(b)?.expected_version,true).await?)});
endpoint!(unarchive_note,s,p:std::result::Result<Path<Uuid>,PathRejection>,b:std::result::Result<Json<Version>,JsonRejection>;{ok(archive(&mut s,path(p)?,body(b)?.expected_version,false).await?)});
async fn duplicate(s:&mut Session<'_>,target:Uuid,kind:&str,expected:i64,destination:Option<Uuid>,confirm:bool)->Result<Uuid> {
    sqlx::query_scalar("SELECT public.resource_duplicate($1,$2,$3,$4,$5,$6)").bind(target).bind(kind).bind(expected).bind(destination).bind(confirm).bind(s.id.0).fetch_one(&mut *s.tx).await.map_err(mutation_error)
}
endpoint!(duplicate_note,s,p:std::result::Result<Path<Uuid>,PathRejection>,b:std::result::Result<Json<DuplicateNote>,JsonRejection>;{let b=body(b)?;let id=duplicate(&mut s,path(p)?,"note",b.expected_version,b.destination_collection_id,b.confirm_exposure).await?;created(notes::get_one(&mut s,id).await?)});
endpoint!(duplicate_collection,s,p:std::result::Result<Path<Uuid>,PathRejection>,b:std::result::Result<Json<DuplicateCollection>,JsonRejection>;{let b=body(b)?;let id=duplicate(&mut s,path(p)?,"collection",b.expected_version,b.destination_parent_id,b.confirm_exposure).await?;created(collections::get_one(&mut s,id).await?)});
endpoint!(trash,s,q:std::result::Result<Query<TrashPage>,QueryRejection>;{let q=query(q)?;let n=Page{after:q.after,limit:q.limit}.size()?;let rows=sqlx::query_scalar("SELECT public.trash_list($1,$2,$3)").bind(q.kind).bind(q.after).bind((n+1) as i32).fetch_all(&mut *s.tx).await.map_err(mutation_error)?;ok(paginated(rows,n,"id"))});
endpoint!(purge,s,p:std::result::Result<Path<Uuid>,PathRejection>,q:std::result::Result<Query<Purge>,QueryRejection>;{let q=query(q)?;sqlx::query("SELECT public.trash_purge($1,$2,$3,$4)").bind(path(p)?).bind(q.expected_version).bind(q.confirm).bind(s.id.0).execute(&mut *s.tx).await.map_err(mutation_error)?;empty()});
