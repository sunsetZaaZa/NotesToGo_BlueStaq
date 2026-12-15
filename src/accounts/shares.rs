//! Share configuration and lineage are private tables. The privileged database
//! entry points check the transaction actor, source authority and versions.
use super::*;
use crate::authorization::Permissions;

#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields,default)]
struct Flags {
    read:bool,edit:bool,read_history:bool,share:bool,delegate_sharing:bool,duplicate:bool,export:bool,
    create_children:bool,delete_children:bool,move_children:bool,
}
impl Default for Flags {
    fn default()->Self {Self{read:true,edit:false,read_history:false,share:false,delegate_sharing:false,duplicate:false,export:false,create_children:false,delete_children:false,move_children:false}}
}
impl Flags {
    fn mask(&self)->Result<i32> {
        let bits=[self.read,self.edit,self.read_history,self.share,self.delegate_sharing,self.duplicate,self.export,self.create_children,self.delete_children,self.move_children];
        let mask=bits.into_iter().enumerate().fold(0,|n,(i,flag)|n|if flag {1_i32<<i} else {0});
        Permissions::grant(mask,true).map(|p|p.bits()).ok_or(BAD)
    }
}
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
struct Recipient {user_id:Uuid,#[serde(default)] permissions:Flags,source_grant_id:Option<Uuid>}
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(super) struct Create {recipients:Vec<Recipient>}
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(super) struct Change {expected_version:i64,recipients:Vec<Recipient>}
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(super) struct Edit {expected_version:i64,permissions:Flags}
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(super) struct Version {expected_version:i64}
fn normalize(entries:Vec<Recipient>)->Result<Value> {
    if entries.len()>100 {return Err(BAD);}
    let mut seen=std::collections::HashSet::new();
    let rows:Result<Vec<Value>>=entries.into_iter().map(|r|{
        if !seen.insert(r.user_id) {return Err(BAD);}
        Ok(json!({"userId":r.user_id,"mask":r.permissions.mask()?,"sourceGrantId":r.source_grant_id}))
    }).collect();
    Ok(json!(rows?))
}
async fn mutate(s:&mut Session<'_>,op:&str,target:Uuid,kind:Option<&str>,expected:Option<i64>,entries:Value,member:Option<Uuid>)->Result<Uuid> {
    sqlx::query_scalar("SELECT public.share_mutate($1,$2,$3,$4,$5,$6,$7)")
        .bind(op).bind(target).bind(kind).bind(expected).bind(entries).bind(member).bind(s.id.0)
        .fetch_one(&mut *s.tx).await.map_err(collections::mutation_error)
}
async fn detail(s:&mut Session<'_>,target:Uuid)->Result<Value> {
    sqlx::query_scalar("SELECT public.share_get($1)").bind(target).fetch_one(&mut *s.tx).await.map_err(collections::mutation_error)
}
async fn listing(s:&mut Session<'_>,mode:&str,target:Option<Uuid>,kind:Option<&str>,page:Page)->Result<Value> {
    let n=page.size()?;
    let rows:Vec<Value>=sqlx::query_scalar("SELECT * FROM public.share_list($1,$2,$3,$4,$5)")
        .bind(mode).bind(target).bind(kind).bind(page.after).bind((n+1) as i32).fetch_all(&mut *s.tx).await.map_err(collections::mutation_error)?;
    Ok(paginated(rows,n,"id"))
}
endpoint!(create_note,s,p:std::result::Result<Path<Uuid>,PathRejection>,b:std::result::Result<Json<Create>,JsonRejection>;{
    let target=path(p)?;let entries=normalize(body(b)?.recipients)?;
    let id=mutate(&mut s,"create",target,Some("note"),None,entries,None).await?;created(detail(&mut s,id).await?)
});
endpoint!(create_collection,s,p:std::result::Result<Path<Uuid>,PathRejection>,b:std::result::Result<Json<Create>,JsonRejection>;{
    let target=path(p)?;let entries=normalize(body(b)?.recipients)?;
    let id=mutate(&mut s,"create",target,Some("collection"),None,entries,None).await?;created(detail(&mut s,id).await?)
});
endpoint!(list_note,s,p:std::result::Result<Path<Uuid>,PathRejection>,q:std::result::Result<Query<Page>,QueryRejection>;{
    ok(listing(&mut s,"resource",Some(path(p)?),Some("note"),query(q)?).await?)
});
endpoint!(list_collection,s,p:std::result::Result<Path<Uuid>,PathRejection>,q:std::result::Result<Query<Page>,QueryRejection>;{
    ok(listing(&mut s,"resource",Some(path(p)?),Some("collection"),query(q)?).await?)
});
endpoint!(get_share,s,p:std::result::Result<Path<Uuid>,PathRejection>;{ok(detail(&mut s,path(p)?).await?)});
endpoint!(recipients,s,p:std::result::Result<Path<Uuid>,PathRejection>;{
    let d=detail(&mut s,path(p)?).await?;ok(json!({"version":d["version"],"recipients":d["recipients"]}))
});
endpoint!(replace,s,p:std::result::Result<Path<Uuid>,PathRejection>,b:std::result::Result<Json<Change>,JsonRejection>;{
    let id=path(p)?;let b=body(b)?;let entries=normalize(b.recipients)?;
    mutate(&mut s,"replace",id,None,Some(b.expected_version),entries,None).await?;ok(detail(&mut s,id).await?)
});
endpoint!(add,s,p:std::result::Result<Path<Uuid>,PathRejection>,b:std::result::Result<Json<Change>,JsonRejection>;{
    let id=path(p)?;let b=body(b)?;let entries=normalize(b.recipients)?;
    mutate(&mut s,"add",id,None,Some(b.expected_version),entries,None).await?;ok(detail(&mut s,id).await?)
});
endpoint!(edit,s,p:std::result::Result<Path<(Uuid,Uuid)>,PathRejection>,b:std::result::Result<Json<Edit>,JsonRejection>;{
    let (id,user)=path(p)?;let b=body(b)?;let entries=normalize(vec![Recipient{user_id:user,permissions:b.permissions,source_grant_id:None}])?;
    mutate(&mut s,"edit",id,None,Some(b.expected_version),entries,None).await?;ok(detail(&mut s,id).await?)
});
endpoint!(remove,s,p:std::result::Result<Path<(Uuid,Uuid)>,PathRejection>,q:std::result::Result<Query<Version>,QueryRejection>;{
    let (id,user)=path(p)?;mutate(&mut s,"remove",id,None,Some(query(q)?.expected_version),Value::Null,Some(user)).await?;empty()
});
endpoint!(revoke,s,p:std::result::Result<Path<Uuid>,PathRejection>,q:std::result::Result<Query<Version>,QueryRejection>;{
    mutate(&mut s,"revoke",path(p)?,None,Some(query(q)?.expected_version),Value::Null,None).await?;empty()
});
endpoint!(leave,s,p:std::result::Result<Path<(Uuid,Uuid)>,PathRejection>,q:std::result::Result<Query<Version>,QueryRejection>;{
    let (id,grant)=path(p)?;mutate(&mut s,"leave",id,None,Some(query(q)?.expected_version),Value::Null,Some(grant)).await?;empty()
});
endpoint!(incoming,s,q:std::result::Result<Query<Page>,QueryRejection>;{ok(listing(&mut s,"incoming",None,None,query(q)?).await?)});
endpoint!(outgoing,s,q:std::result::Result<Query<Page>,QueryRejection>;{ok(listing(&mut s,"outgoing",None,None,query(q)?).await?)});
endpoint!(history,s,p:std::result::Result<Path<Uuid>,PathRejection>,q:std::result::Result<Query<Page>,QueryRejection>;{
    let id=path(p)?;let q=query(q)?;let n=q.size()?;
    let rows:Vec<Value>=sqlx::query_scalar("SELECT * FROM public.share_history($1,$2,$3)").bind(id).bind(q.after).bind((n+1) as i32).fetch_all(&mut *s.tx).await.map_err(collections::mutation_error)?;
    ok(paginated(rows,n,"id"))
});
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn default_is_read_only_and_delegate_requires_share(){
        assert_eq!(Flags::default().mask().unwrap(),1);
        assert!(Flags{delegate_sharing:true,..Flags::default()}.mask().is_err());
        assert!(Flags{read:false,..Flags::default()}.mask().is_err());
    }
    #[test] fn duplicate_recipient_and_unknown_flag_rejected(){
        let id=Uuid::new_v4();
        let r=||Recipient{user_id:id,permissions:Flags::default(),source_grant_id:None};
        assert!(normalize(vec![r(),r()]).is_err());
        assert!(serde_json::from_value::<Flags>(json!({"admin":true})).is_err());
        assert!(serde_json::from_str::<Flags>(r#"{"share":true,"share":false}"#).is_err());
    }
}
