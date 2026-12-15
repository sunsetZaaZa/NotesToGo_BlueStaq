use super::*;

async fn profile(s: &mut Session<'_>) -> Result<Value> {
    let mut value: Value = sqlx::query_scalar("SELECT jsonb_build_object('id',id,'displayName',display_name,'preferences',preferences,'version',version) FROM public.users WHERE id=$1")
        .bind(s.user).fetch_one(&mut *s.tx).await?;
    value["verifiedEmail"] = json!(s.email);
    Ok(value)
}
endpoint!(me,s, ; { ok(profile(&mut s).await?) });

#[derive(Deserialize)]
#[serde(rename_all="camelCase", deny_unknown_fields)]
pub(super) struct Update { expected_version: i64, display_name: Option<String>, preferences: Option<Value> }
endpoint!(update,s,input: std::result::Result<Json<Update>,JsonRejection>; {
    let input=body(input)?;
    if input.display_name.is_none() && input.preferences.is_none() { return Err(BAD); }
    let name=input.display_name.map(|v|text(v,512,false)).transpose()?;
    if input.preferences.as_ref().is_some_and(|v| !v.is_object() || v.to_string().len()>16384 || v.to_string().contains("\\u0000")) { return Err(BAD); }
    let current:i64=sqlx::query_scalar("SELECT version FROM public.users WHERE id=$1").bind(s.user).fetch_one(&mut *s.tx).await?;
    version(current,input.expected_version)?;
    sqlx::query("UPDATE public.users SET display_name=CASE WHEN $2::text IS NULL THEN display_name ELSE nullif($2,'') END, preferences=coalesce($3,preferences), version=version+1,updated_at=now() WHERE id=$1")
        .bind(s.user).bind(name).bind(input.preferences).execute(&mut *s.tx).await?;
    s.audit("user.update",s.user,json!({})).await?;
    ok(profile(&mut s).await?)
});

#[derive(Deserialize)]
#[serde(rename_all="camelCase", deny_unknown_fields)]
pub(super) struct Directory { team_id: Option<Uuid>, exact: Option<String>, after: Option<Uuid>, limit: Option<i64> }
endpoint!(directory,s,input: std::result::Result<Query<Directory>,QueryRejection>; {
    let input=query(input)?;
    if input.team_id.is_none() && input.exact.is_none() { return Err(BAD); }
    let exact=input.exact.map(|v|text(v,512,true)).transpose()?;
    if let Some(team)=input.team_id { s.member(team).await?; }
    let page=Page{after:input.after,limit:input.limit}; let n=page.size()?;
    // No email/subject/issuer exposure and no global enumeration. Exact ID/name matching is scoped too.
    let rows=sqlx::query_scalar::<_,Value>("SELECT jsonb_build_object('id',u.id,'displayName',u.display_name) FROM public.users u WHERE u.enabled AND ($1::uuid IS NULL OR u.id>$1) AND ($2::text IS NULL OR u.id::text=$2 OR u.display_name=$2) AND (($3::uuid IS NULL AND (u.id=$4 OR EXISTS(SELECT 1 FROM public.team_members a JOIN public.team_members b ON a.team_id=b.team_id WHERE a.user_id=$4 AND b.user_id=u.id))) OR ($3::uuid IS NOT NULL AND EXISTS(SELECT 1 FROM public.team_members m WHERE m.team_id=$3 AND m.user_id=u.id))) ORDER BY u.id LIMIT $5")
        .bind(page.after).bind(exact).bind(input.team_id).bind(s.user).bind(n+1).fetch_all(&mut *s.tx).await?;
    ok(paginated(rows,n,"id"))
});
