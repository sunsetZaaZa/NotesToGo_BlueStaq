//! Notes API. All content writes share the account/ACL transaction, and SQL
//! functions create immutable revision snapshots before commit.
use super::*;
use super::note_content::validate;

const METADATA:&str="jsonb_build_object('id',r.id,'ownerId',r.owner_id,'createdBy',r.created_by,'parentId',public.acl_visible_parent(r.id),'title',n.title,'contentFormat',n.content_format,'contentSchemaVersion',n.content_schema_version,'version',r.version,'archivedAt',r.archived_at,'effectivelyArchived',public.collection_effectively_archived(r.id),'createdAt',r.created_at,'updatedAt',r.updated_at,'permissions',public.acl_mask(r.id))";
pub(super) async fn get_one(s:&mut Session<'_>,target:Uuid)->Result<Value> {
    crate::authorization::require(&mut s.tx,target,&[crate::authorization::Capability::Read]).await?;
    sqlx::query_scalar(&format!("SELECT {METADATA} || jsonb_build_object('content',n.content) FROM public.resources r JOIN public.notes n ON n.resource_id=r.id WHERE r.id=$1"))
        .bind(target).fetch_optional(&mut *s.tx).await?.ok_or(MISSING)
}
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(super) struct Create {title:String,content_format:String,content_schema_version:i32,#[serde(deserialize_with="super::note_content::strict_value")] content:Value,collection_id:Option<Uuid>,#[serde(default)] accept_inherited_access:bool}
fn present<'de,D,T>(d:D)->std::result::Result<Option<T>,D::Error> where D:serde::Deserializer<'de>,T:Deserialize<'de> {T::deserialize(d).map(Some)}
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(super) struct Update {
    expected_version:i64,
    #[serde(default,deserialize_with="present")] title:Option<String>,
    #[serde(default,deserialize_with="present")] content_format:Option<String>,
    #[serde(default,deserialize_with="present")] content_schema_version:Option<i32>,
    #[serde(default,deserialize_with="super::note_content::strict_present")] content:Option<Value>,
}
fn nullable<'de,D:serde::Deserializer<'de>>(d:D)->std::result::Result<Option<Uuid>,D::Error> {Option::<Uuid>::deserialize(d)}
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(super) struct Move {expected_version:i64,#[serde(deserialize_with="nullable")] collection_id:Option<Uuid>,#[serde(default)] confirm_exposure:bool}
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(super) struct Version {expected_version:i64}
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(super) struct Restore {expected_version:i64,#[serde(default)] confirm_exposure:bool}
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(super) struct Listing {collection_id:Option<Uuid>,#[serde(default)] root_only:bool,after:Option<Uuid>,limit:Option<i64>,#[serde(default)] archived:bool}
endpoint!(list,s,q:std::result::Result<Query<Listing>,QueryRejection>;{
    let q=query(q)?;let n=Page{after:q.after,limit:q.limit}.size()?;
    if q.root_only && q.collection_id.is_some() {return Err(BAD);}
    if let Some(parent)=q.collection_id {
        let visible:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM public.collections WHERE resource_id=$1)").bind(parent).fetch_one(&mut *s.tx).await?;
        if !visible {return Err(MISSING);}
    }
    let rows:Vec<Value>=sqlx::query_scalar(&format!("SELECT {METADATA} FROM public.resources r JOIN public.notes n ON n.resource_id=r.id WHERE ($1::uuid IS NULL OR public.acl_visible_parent(r.id)=$1) AND (NOT $2 OR public.acl_visible_parent(r.id) IS NULL) AND ($3::uuid IS NULL OR r.id>$3) AND ($4 OR NOT public.collection_effectively_archived(r.id)) ORDER BY r.id LIMIT $5"))
        .bind(q.collection_id).bind(q.root_only).bind(q.after).bind(q.archived).bind(n+1).fetch_all(&mut *s.tx).await?;
    ok(paginated(rows,n,"id"))
});
endpoint!(get_note,s,p:std::result::Result<Path<Uuid>,PathRejection>;{ok(get_one(&mut s,path(p)?).await?)});
endpoint!(create,s,b:std::result::Result<Json<Create>,JsonRejection>;{
    let b=body(b)?;let title=text(b.title,512,true)?;let search=validate(&b.content_format,b.content_schema_version,&b.content)?;
    let target:Uuid=sqlx::query_scalar("SELECT public.note_create($1,$2,$3,$4,$5,$6,$7,$8)")
        .bind(title).bind(b.content_format).bind(b.content_schema_version).bind(b.content).bind(search).bind(b.collection_id).bind(b.accept_inherited_access).bind(s.id.0)
        .fetch_one(&mut *s.tx).await.map_err(collections::mutation_error)?;
    created(get_one(&mut s,target).await?)
});
endpoint!(update,s,p:std::result::Result<Path<Uuid>,PathRejection>,b:std::result::Result<Json<Update>,JsonRejection>;{
    let target=path(p)?;let b=body(b)?;
    let title=b.title.map(|v|text(v,512,true)).transpose()?;
    let search=match (&b.content_format,b.content_schema_version,&b.content) {
        (Some(f),Some(v),Some(c))=>Some(validate(f,v,c)?), (None,None,None) if title.is_some()=>None,_=>return Err(BAD),
    };
    sqlx::query("SELECT public.note_update($1,$2,$3,$4,$5,$6,$7,$8)")
        .bind(target).bind(b.expected_version).bind(title).bind(b.content_format).bind(b.content_schema_version).bind(b.content).bind(search).bind(s.id.0)
        .execute(&mut *s.tx).await.map_err(collections::mutation_error)?;
    ok(get_one(&mut s,target).await?)
});
endpoint!(move_note,s,p:std::result::Result<Path<Uuid>,PathRejection>,b:std::result::Result<Json<Move>,JsonRejection>;{
    let target=path(p)?;let b=body(b)?;
    sqlx::query("SELECT public.note_move($1,$2,$3,$4,$5)").bind(target).bind(b.expected_version).bind(b.collection_id).bind(b.confirm_exposure).bind(s.id.0)
        .execute(&mut *s.tx).await.map_err(collections::mutation_error)?;
    ok(get_one(&mut s,target).await?)
});
endpoint!(remove,s,p:std::result::Result<Path<Uuid>,PathRejection>,q:std::result::Result<Query<Version>,QueryRejection>;{
    sqlx::query("SELECT public.note_delete($1,$2,$3)").bind(path(p)?).bind(query(q)?.expected_version).bind(s.id.0)
        .execute(&mut *s.tx).await.map_err(collections::mutation_error)?;empty()
});
endpoint!(restore,s,p:std::result::Result<Path<Uuid>,PathRejection>,b:std::result::Result<Json<Restore>,JsonRejection>;{
    let target=path(p)?;let b=body(b)?;
    sqlx::query("SELECT public.note_restore($1,$2,$3,$4)").bind(target).bind(b.expected_version).bind(b.confirm_exposure).bind(s.id.0)
        .execute(&mut *s.tx).await.map_err(collections::mutation_error)?;
    ok(get_one(&mut s,target).await?)
});
