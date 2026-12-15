//! Historical content is a separate permission boundary. No old ACL or parent
//! metadata is exposed or restored. The session holds the ACL lock throughout.
use super::*;
use crate::authorization::Capability::{Edit, Read, ReadHistory};

const SUMMARY:&str="jsonb_build_object('noteId',note_id,'version',version,'title',title,'contentFormat',content_format,'contentSchemaVersion',content_schema_version,'authorId',author_id,'createdAt',created_at,'restoredFromVersion',restored_from_version)";
async fn authorize(s:&mut Session<'_>,target:Uuid,write:bool)->Result<i64> {
    // First check that the target is a visible note, not a collection.
    crate::authorization::require(&mut s.tx,target,&[Read]).await?;
    let current:i64=sqlx::query_scalar("SELECT version FROM public.resources WHERE id=$1 AND kind='note'")
        .bind(target).fetch_optional(&mut *s.tx).await?.ok_or(MISSING)?;
    crate::authorization::require(&mut s.tx,target,if write {&[ReadHistory,Edit]} else {&[ReadHistory]}).await?;
    Ok(current)
}
async fn snapshot(s:&mut Session<'_>,target:Uuid,v:i64)->Result<Value> {
    if v<1 {return Err(BAD);}
    sqlx::query_scalar(&format!("SELECT {SUMMARY} || jsonb_build_object('content',content) FROM public.note_revisions WHERE note_id=$1 AND version=$2"))
        .bind(target).bind(v).fetch_optional(&mut *s.tx).await?.ok_or(MISSING)
}
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(super) struct Listing {after:Option<i64>,limit:Option<i64>}
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(super) struct Compare {from_version:i64,to_version:i64}
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(super) struct Restore {expected_version:i64}
endpoint!(list,s,p:std::result::Result<Path<Uuid>,PathRejection>,q:std::result::Result<Query<Listing>,QueryRejection>;{
    let target=path(p)?;let q=query(q)?;
    let current=authorize(&mut s,target,false).await?;
    let n=Page{after:None,limit:q.limit}.size()?;
    if q.after.is_some_and(|v|v<1) {return Err(BAD);}
    let rows:Vec<Value>=sqlx::query_scalar(&format!("SELECT {SUMMARY} FROM public.note_revisions WHERE note_id=$1 AND ($2::bigint IS NULL OR version>$2) ORDER BY version LIMIT $3"))
        .bind(target).bind(q.after).bind(n+1).fetch_all(&mut *s.tx).await?;
    let mut result=paginated(rows,n,"version");result["currentVersion"]=json!(current);ok(result)
});
endpoint!(get_revision,s,p:std::result::Result<Path<(Uuid,i64)>,PathRejection>;{
    let (target,v)=path(p)?;authorize(&mut s,target,false).await?;ok(snapshot(&mut s,target,v).await?)
});
endpoint!(compare,s,p:std::result::Result<Path<Uuid>,PathRejection>,q:std::result::Result<Query<Compare>,QueryRejection>;{
    let target=path(p)?;let q=query(q)?;authorize(&mut s,target,false).await?;
    let from=snapshot(&mut s,target,q.from_version).await?;let to=snapshot(&mut s,target,q.to_version).await?;
    let fields=["title","contentFormat","contentSchemaVersion","content"];
    let changed:Vec<&str>=fields.into_iter().filter(|key|from[*key]!=to[*key]).collect();
    ok(json!({"from":from,"to":to,"changedFields":changed}))
});
endpoint!(restore,s,p:std::result::Result<Path<(Uuid,i64)>,PathRejection>,b:std::result::Result<Json<Restore>,JsonRejection>;{
    let (target,source)=path(p)?;let b=body(b)?;
    let current=authorize(&mut s,target,true).await?;
    if b.expected_version<1 {return Err(BAD);}
    if b.expected_version!=current {return Err(Fault(CONFLICT.0,CONFLICT.1,CONFLICT.2,Some((b.expected_version,current))));}
    if source<1||source==current {return Err(BAD);}
    let old=snapshot(&mut s,target,source).await?;
    let format=old["contentFormat"].as_str().ok_or(UNAVAILABLE)?;
    let schema=old["contentSchemaVersion"].as_i64().and_then(|v|i32::try_from(v).ok()).ok_or(UNAVAILABLE)?;
    let search=super::note_content::validate(format,schema,&old["content"])?;
    sqlx::query("SELECT public.note_restore_revision($1,$2,$3,$4,$5)")
        .bind(target).bind(source).bind(b.expected_version).bind(search).bind(s.id.0).execute(&mut *s.tx).await.map_err(collections::mutation_error)?;
    ok(notes::get_one(&mut s,target).await?)
});
