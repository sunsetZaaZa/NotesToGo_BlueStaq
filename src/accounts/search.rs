//! Unified authorized resource discovery. Cursors are navigation hints, not
//! credentials: every page is evaluated with the current transaction actor.
use super::*;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::Serialize;

#[derive(Deserialize, Default)]
#[serde(rename_all="camelCase", deny_unknown_fields)]
pub(super) struct Listing {
    q: Option<String>, #[serde(rename="type")] kind: Option<String>,
    collection_id: Option<Uuid>, parent_id: Option<Uuid>, root_only: Option<bool>,
    tag_id: Option<Uuid>, favorite: Option<bool>, pinned: Option<bool>,
    #[serde(default)] archived: bool,
    sort: Option<String>, after: Option<Uuid>, cursor: Option<String>, limit: Option<i64>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Spec {
    actor: Uuid, route: String, kind: String, scope: String, parent: Option<Uuid>,
    q: Option<String>, tag: Option<Uuid>, favorite: Option<bool>, pinned: Option<bool>,
    archived: bool, sort: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Cursor { v: u8, spec: Spec, last: Uuid }
fn encode(spec: &Spec, last: Uuid) -> Result<String> {
    Ok(URL_SAFE_NO_PAD.encode(serde_json::to_vec(&Cursor{v:1,spec:spec.clone(),last}).map_err(|_|UNAVAILABLE)?))
}
fn decode(spec: &Spec, token: &str) -> Result<Uuid> {
    if token.is_empty() || token.len()>4096 {return Err(BAD);}
    let raw=URL_SAFE_NO_PAD.decode(token).map_err(|_|BAD)?;
    let cursor:Cursor=serde_json::from_slice(&raw).map_err(|_|BAD)?;
    if cursor.v!=1 || &cursor.spec!=spec {return Err(BAD);}
    Ok(cursor.last)
}

async fn page(s:&mut Session<'_>, q:Listing, route:&str, path_parent:Option<Uuid>)->Result<(Status,Value)> {
    let n=Page{after:q.after,limit:q.limit}.size()?;
    let search=route=="search";
    let (kind,scope,parent)=match route {
        "search"=>{
            if q.parent_id.is_some() || q.root_only.is_some() || q.after.is_some() {return Err(BAD);}
            (q.kind.as_deref().unwrap_or("all"),if q.collection_id.is_some(){"children"}else{"all"},q.collection_id)
        },
        "notes"=>{
            if q.kind.is_some() || q.parent_id.is_some() || (q.root_only==Some(true) && q.collection_id.is_some()) {return Err(BAD);}
            ("note",if q.collection_id.is_some(){"children"}else if q.root_only==Some(true){"root"}else{"all"},q.collection_id)
        },
        "collections"=>{
            if q.kind.is_some() || q.collection_id.is_some() || q.root_only.is_some() {return Err(BAD);}
            ("collection",if q.parent_id.is_some(){"children"}else{"root"},q.parent_id)
        },
        "children"|"collectionNotes"=>{
            if q.kind.is_some() || q.collection_id.is_some() || q.parent_id.is_some() || q.root_only.is_some() {return Err(BAD);}
            (if route=="children"{"collection"}else{"note"},"children",Some(path_parent.ok_or(BAD)?))
        },
        _=>return Err(BAD),
    };
    if !matches!(kind,"all"|"note"|"collection") || (kind=="collection" && q.tag_id.is_some()) {return Err(BAD);}
    let term=q.q.map(|v|text(v,256,true).map(|v|v.trim().to_owned())).transpose()?;
    if search && term.is_none() {return Err(BAD);}
    let sort=q.sort.unwrap_or_else(||if search {"relevance".into()}else{"id".into()});
    if !matches!(sort.as_str(),"id"|"name"|"updated"|"relevance") || (sort=="relevance" && term.is_none())
        || (q.after.is_some() && (sort!="id" || q.cursor.is_some())) {return Err(BAD);}
    let spec=Spec{actor:s.user,route:route.into(),kind:kind.into(),scope:scope.into(),parent,q:term,
        tag:q.tag_id,favorite:q.favorite,pinned:q.pinned,archived:q.archived,sort};
    let after=match q.cursor {Some(ref c)=>Some(decode(&spec,c)?),None=>q.after};
    let mut rows:Vec<Value>=sqlx::query_scalar("SELECT public.resource_search_page($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)")
        .bind(&spec.kind).bind(&spec.scope).bind(spec.parent).bind(&spec.q).bind(spec.tag)
        .bind(spec.favorite).bind(spec.pinned).bind(spec.archived).bind(&spec.sort)
        .bind(after).bind(q.after.is_some()).bind((n+1) as i32).bind(search)
        .fetch_all(&mut *s.tx).await.map_err(collections::mutation_error)?;
    let more=rows.len()>n as usize;
    if more {rows.truncate(n as usize);}
    let last=if more {Some(rows.last().and_then(|x|x.get("id")).and_then(Value::as_str).and_then(|x|Uuid::parse_str(x).ok()).ok_or(UNAVAILABLE)?)}else{None};
    let next=last.map(|x|encode(&spec,x)).transpose()?;
    // Existing list clients retain UUID nextAfter with the original id order.
    // For other sorts only nextCursor can represent the navigation boundary.
    let legacy=if !search && spec.sort=="id" {last}else{None};
    ok(json!({"items":rows,"nextAfter":legacy,"nextCursor":next}))
}
endpoint!(search,s,q:std::result::Result<Query<Listing>,QueryRejection>;{page(&mut s,query(q)?,"search",None).await});
endpoint!(notes,s,q:std::result::Result<Query<Listing>,QueryRejection>;{page(&mut s,query(q)?,"notes",None).await});
endpoint!(collections,s,q:std::result::Result<Query<Listing>,QueryRejection>;{page(&mut s,query(q)?,"collections",None).await});
endpoint!(children,s,p:std::result::Result<Path<Uuid>,PathRejection>,q:std::result::Result<Query<Listing>,QueryRejection>;{page(&mut s,query(q)?,"children",Some(path(p)?)).await});
endpoint!(collection_notes,s,p:std::result::Result<Path<Uuid>,PathRejection>,q:std::result::Result<Query<Listing>,QueryRejection>;{page(&mut s,query(q)?,"collectionNotes",Some(path(p)?)).await});

#[cfg(test)]
mod tests {
    use super::*;
    fn spec()->Spec {Spec{actor:Uuid::new_v4(),route:"search".into(),kind:"all".into(),scope:"all".into(),parent:None,q:Some("café".into()),tag:None,favorite:None,pinned:None,archived:false,sort:"relevance".into()}}
    #[test] fn cursor_is_bounded_and_scoped() {
        let s=spec();let last=Uuid::new_v4();let token=encode(&s,last).unwrap();
        assert_eq!(decode(&s,&token).unwrap(),last);
        let mut other=s.clone();other.actor=Uuid::new_v4();assert!(decode(&other,&token).is_err());
        let mut other=s.clone();other.q=Some("different".into());assert!(decode(&other,&token).is_err());
        let mut other=s.clone();other.sort="name".into();assert!(decode(&other,&token).is_err());
        let mut other=s.clone();other.archived=true;assert!(decode(&other,&token).is_err());
        assert!(decode(&s,"!").is_err());assert!(decode(&s,&"a".repeat(4097)).is_err());
    }
}
