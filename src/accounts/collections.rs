//! Collection API uses the existing authenticated Session and narrow database
//! mutations. The runtime has no unrestricted UPDATE/INSERT on content tables.
use super::*;

const HIERARCHY: Fault = Fault(Status::UNPROCESSABLE_ENTITY,"INVALID_HIERARCHY","Invalid collection hierarchy or destination.",None);
const EXPOSURE: Fault = Fault(Status::PRECONDITION_FAILED,"EXPOSURE_CONFIRMATION_REQUIRED","Explicit acceptance of inherited sharing is required.",None);
pub(super) fn mutation_error(err:sqlx::Error)->Fault {
    match err.as_database_error().and_then(|e|e.code()).as_deref() {
        Some("P0400")=>BAD, Some("P0403")=>DENIED, Some("P0404")=>MISSING,
        Some("P0409")=>{
            let versions=err.as_database_error().and_then(|e|e.message().split_once(':')).and_then(|(a,b)|Some((a.parse::<i64>().ok()?,b.parse::<i64>().ok()?))).filter(|(a,b)|*a>0&&*b>0);
            Fault(CONFLICT.0,CONFLICT.1,CONFLICT.2,versions)
        }, Some("P0412")=>EXPOSURE, Some("P0422")=>HIERARCHY,
        Some("P0423")=>Fault(Status::UNPROCESSABLE_ENTITY,"REVISION_ATTACHMENTS_UNSUPPORTED","Historical attachment restoration is not yet supported.",None),
        _=>UNAVAILABLE,
    }
}
impl From<crate::authorization::AccessError> for Fault {
    fn from(err:crate::authorization::AccessError)->Self {
        use crate::authorization::AccessError::*;
        match err { Hidden=>MISSING, Forbidden=>DENIED, Unavailable=>UNAVAILABLE }
    }
}
const COLLECTION: &str = "jsonb_build_object('id',r.id,'ownerId',r.owner_id,'createdBy',r.created_by,'parentId',public.acl_visible_parent(r.id),'name',c.name,'description',c.description,'version',r.version,'archivedAt',r.archived_at,'effectivelyArchived',public.collection_effectively_archived(r.id),'createdAt',r.created_at,'updatedAt',r.updated_at,'permissions',public.acl_mask(r.id))";
const NOTE: &str = "jsonb_build_object('id',r.id,'ownerId',r.owner_id,'createdBy',r.created_by,'parentId',public.acl_visible_parent(r.id),'title',n.title,'contentFormat',n.content_format,'contentSchemaVersion',n.content_schema_version,'version',r.version,'archivedAt',r.archived_at,'effectivelyArchived',public.collection_effectively_archived(r.id),'createdAt',r.created_at,'updatedAt',r.updated_at,'permissions',public.acl_mask(r.id))";
pub(super) async fn get_one(s:&mut Session<'_>,target:Uuid)->Result<Value> {
    crate::authorization::require(&mut s.tx,target,&[crate::authorization::Capability::Read]).await?;
    sqlx::query_scalar(&format!("SELECT {COLLECTION} FROM public.resources r JOIN public.collections c ON c.resource_id=r.id WHERE r.id=$1"))
        .bind(target).fetch_optional(&mut *s.tx).await?.ok_or(MISSING)
}
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(super) struct Create { name:String, #[serde(default)] description:String, parent_id:Option<Uuid>, #[serde(default)] accept_inherited_access:bool }
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(super) struct Update { expected_version:i64, name:Option<String>, description:Option<String> }
fn nullable_parent<'de,D:serde::Deserializer<'de>>(d:D)->std::result::Result<Option<Uuid>,D::Error> { Option::<Uuid>::deserialize(d) }
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(super) struct Move { expected_version:i64, #[serde(deserialize_with="nullable_parent")] parent_id:Option<Uuid>, #[serde(default)] confirm_exposure:bool }
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(super) struct Version { expected_version:i64 }
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(super) struct Restore { expected_version:i64, #[serde(default)] confirm_exposure:bool }
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(super) struct Listing { parent_id:Option<Uuid>, after:Option<Uuid>, limit:Option<i64>, #[serde(default)] archived:bool }
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(super) struct Children { after:Option<Uuid>, limit:Option<i64>, #[serde(default)] archived:bool }
async fn page(s:&mut Session<'_>,parent:Option<Uuid>,after:Option<Uuid>,limit:Option<i64>,archived:bool,notes:bool)->Result<Value> {
    let n=Page{after,limit}.size()?;
    if let Some(id)=parent { get_one(s,id).await?; }
    let (projection,join)=if notes {(NOTE,"public.notes n ON n.resource_id=r.id")}else{(COLLECTION,"public.collections c ON c.resource_id=r.id")};
    let statement=format!("SELECT {projection} FROM public.resources r JOIN {join} WHERE public.acl_visible_parent(r.id) IS NOT DISTINCT FROM $1::uuid AND ($2::uuid IS NULL OR r.id>$2) AND ($3 OR NOT public.collection_effectively_archived(r.id)) ORDER BY r.id LIMIT $4");
    let rows:Vec<Value>=sqlx::query_scalar(&statement).bind(parent).bind(after).bind(archived).bind(n+1).fetch_all(&mut *s.tx).await?;
    Ok(paginated(rows,n,"id"))
}
endpoint!(list,s,q:std::result::Result<Query<Listing>,QueryRejection>;{
    let q=query(q)?; ok(page(&mut s,q.parent_id,q.after,q.limit,q.archived,false).await?)
});
endpoint!(get_collection,s,p:std::result::Result<Path<Uuid>,PathRejection>;{ok(get_one(&mut s,path(p)?).await?)});
endpoint!(children,s,p:std::result::Result<Path<Uuid>,PathRejection>,q:std::result::Result<Query<Children>,QueryRejection>;{
    let q=query(q)?; ok(page(&mut s,Some(path(p)?),q.after,q.limit,q.archived,false).await?)
});
endpoint!(notes,s,p:std::result::Result<Path<Uuid>,PathRejection>,q:std::result::Result<Query<Children>,QueryRejection>;{
    let q=query(q)?; ok(page(&mut s,Some(path(p)?),q.after,q.limit,q.archived,true).await?)
});
endpoint!(create,s,b:std::result::Result<Json<Create>,JsonRejection>;{
    let b=body(b)?;
    let target:Uuid=sqlx::query_scalar("SELECT public.collection_create($1,$2,$3,$4,$5)")
        .bind(text(b.name,512,true)?).bind(text(b.description,8192,false)?).bind(b.parent_id).bind(b.accept_inherited_access).bind(s.id.0)
        .fetch_one(&mut *s.tx).await.map_err(mutation_error)?;
    created(get_one(&mut s,target).await?)
});
endpoint!(update,s,p:std::result::Result<Path<Uuid>,PathRejection>,b:std::result::Result<Json<Update>,JsonRejection>;{
    let target=path(p)?;let b=body(b)?;
    let name=b.name.map(|v|text(v,512,true)).transpose()?;let description=b.description.map(|v|text(v,8192,false)).transpose()?;
    sqlx::query("SELECT public.collection_update($1,$2,$3,$4,$5)").bind(target).bind(b.expected_version).bind(name).bind(description).bind(s.id.0)
        .execute(&mut *s.tx).await.map_err(mutation_error)?;
    ok(get_one(&mut s,target).await?)
});
endpoint!(move_collection,s,p:std::result::Result<Path<Uuid>,PathRejection>,b:std::result::Result<Json<Move>,JsonRejection>;{
    let target=path(p)?;let b=body(b)?;
    sqlx::query("SELECT public.collection_move($1,$2,$3,$4,$5)").bind(target).bind(b.expected_version).bind(b.parent_id).bind(b.confirm_exposure).bind(s.id.0)
        .execute(&mut *s.tx).await.map_err(mutation_error)?;
    ok(get_one(&mut s,target).await?)
});
async fn archive_change(s:&mut Session<'_>,target:Uuid,v:i64,state:bool)->Result<(Status,Value)> {
    sqlx::query("SELECT public.collection_archive($1,$2,$3,$4)").bind(target).bind(v).bind(state).bind(s.id.0)
        .execute(&mut *s.tx).await.map_err(mutation_error)?;
    ok(get_one(s,target).await?)
}
endpoint!(archive,s,p:std::result::Result<Path<Uuid>,PathRejection>,b:std::result::Result<Json<Version>,JsonRejection>;{archive_change(&mut s,path(p)?,body(b)?.expected_version,true).await});
endpoint!(unarchive,s,p:std::result::Result<Path<Uuid>,PathRejection>,b:std::result::Result<Json<Version>,JsonRejection>;{archive_change(&mut s,path(p)?,body(b)?.expected_version,false).await});
endpoint!(remove,s,p:std::result::Result<Path<Uuid>,PathRejection>,q:std::result::Result<Query<Version>,QueryRejection>;{
    sqlx::query("SELECT public.collection_delete($1,$2,$3)").bind(path(p)?).bind(query(q)?.expected_version).bind(s.id.0)
        .execute(&mut *s.tx).await.map_err(mutation_error)?;empty()
});
endpoint!(restore,s,p:std::result::Result<Path<Uuid>,PathRejection>,b:std::result::Result<Json<Restore>,JsonRejection>;{
    let target=path(p)?;let b=body(b)?;
    sqlx::query("SELECT public.collection_restore($1,$2,$3,$4)").bind(target).bind(b.expected_version).bind(b.confirm_exposure).bind(s.id.0)
        .execute(&mut *s.tx).await.map_err(mutation_error)?;
    ok(get_one(&mut s,target).await?)
});
