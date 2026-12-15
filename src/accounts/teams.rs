use super::*;
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(super) struct Create { name:String, #[serde(default)] description:String }
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(super) struct Update { expected_version:i64, name:Option<String>, description:Option<String> }
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(super) struct Expected { expected_version:i64 }
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(super) struct ChangeRole { expected_version:i64, role:String }
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(super) struct Transfer { expected_version:i64, user_id:Uuid }
endpoint!(create,s,input:std::result::Result<Json<Create>,JsonRejection>; {
    let input=body(input)?; let name=text(input.name,512,true)?; let description=text(input.description,8192,false)?;
    let id:Uuid=sqlx::query_scalar("INSERT INTO public.teams(name,description,owner_id) VALUES($1,$2,$3) RETURNING id").bind(name).bind(description).bind(s.user).fetch_one(&mut *s.tx).await?;
    sqlx::query("INSERT INTO public.team_members(team_id,user_id,role) VALUES($1,$2,'owner')").bind(id).bind(s.user).execute(&mut *s.tx).await?;
    s.audit("team.create",id,json!({})).await?;
    created(s.team(id).await?)
});
endpoint!(list,s,input:std::result::Result<Query<Page>,QueryRejection>; {
    let page=query(input)?; let n=page.size()?;
    let rows=sqlx::query_scalar::<_,Value>("SELECT jsonb_build_object('id',t.id,'name',t.name,'description',t.description,'ownerId',t.owner_id,'version',t.version,'role',m.role) FROM public.teams t JOIN public.team_members m ON m.team_id=t.id WHERE m.user_id=$1 AND ($2::uuid IS NULL OR t.id>$2) ORDER BY t.id LIMIT $3").bind(s.user).bind(page.after).bind(n+1).fetch_all(&mut *s.tx).await?;
    ok(paginated(rows,n,"id"))
});
endpoint!(get_team,s,input:std::result::Result<Path<Uuid>,PathRejection>; { ok(s.team(path(input)?).await?) });
endpoint!(update,s,p:std::result::Result<Path<Uuid>,PathRejection>,input:std::result::Result<Json<Update>,JsonRejection>; {
    let id=path(p)?; let input=body(input)?; let (actor,v)=s.member(id).await?;
    if !matches!(actor.as_str(),"owner"|"admin") {return Err(DENIED);}
    version(v,input.expected_version)?;
    if input.name.is_none() && input.description.is_none() {return Err(BAD);}
    let name=input.name.map(|x|text(x,512,true)).transpose()?; let desc=input.description.map(|x|text(x,8192,false)).transpose()?;
    sqlx::query("UPDATE public.teams SET name=coalesce($2,name),description=coalesce($3,description),version=version+1,updated_at=now() WHERE id=$1").bind(id).bind(name).bind(desc).execute(&mut *s.tx).await?;
    s.audit("team.update",id,json!({})).await?; ok(s.team(id).await?)
});
endpoint!(remove,s,p:std::result::Result<Path<Uuid>,PathRejection>,input:std::result::Result<Json<Expected>,JsonRejection>; {
    let id=path(p)?; let input=body(input)?; let (actor,v)=s.member(id).await?;
    if actor!="owner" {return Err(DENIED);} version(v,input.expected_version)?;
    // Membership and invitations are team-local; personal resources and audit records survive.
    sqlx::query("DELETE FROM public.team_invitations WHERE team_id=$1").bind(id).execute(&mut *s.tx).await?;
    sqlx::query("DELETE FROM public.team_members WHERE team_id=$1").bind(id).execute(&mut *s.tx).await?;
    sqlx::query("DELETE FROM public.teams WHERE id=$1").bind(id).execute(&mut *s.tx).await?;
    s.audit("team.delete",id,json!({})).await?; empty()
});
endpoint!(members,s,p:std::result::Result<Path<Uuid>,PathRejection>,input:std::result::Result<Query<Page>,QueryRejection>; {
    let id=path(p)?; s.member(id).await?; let page=query(input)?; let n=page.size()?;
    let rows=sqlx::query_scalar::<_,Value>("SELECT jsonb_build_object('userId',u.id,'displayName',u.display_name,'role',m.role,'enabled',u.enabled) FROM public.team_members m JOIN public.users u ON u.id=m.user_id WHERE m.team_id=$1 AND ($2::uuid IS NULL OR u.id>$2) ORDER BY u.id LIMIT $3").bind(id).bind(page.after).bind(n+1).fetch_all(&mut *s.tx).await?;
    ok(paginated(rows,n,"userId"))
});
endpoint!(change_role,s,p:std::result::Result<Path<(Uuid,Uuid)>,PathRejection>,input:std::result::Result<Json<ChangeRole>,JsonRejection>; {
    let (id,target)=path(p)?; let input=body(input)?; let (actor,v)=s.member(id).await?;
    let new_role=role(&input.role)?; let old=s.target_role(id,target).await?;
    if !can_manage(&actor,&old) || !can_manage(&actor,new_role) {return Err(DENIED);} version(v,input.expected_version)?;
    if old!=new_role {
        sqlx::query("UPDATE public.team_members SET role=$3 WHERE team_id=$1 AND user_id=$2").bind(id).bind(target).bind(new_role).execute(&mut *s.tx).await?;
        // Any invitation issued under now-lost authority is revoked permanently.
        if new_role=="member" { revoke_issued(&mut s,id,target,false).await?; }
        s.bump(id).await?; s.audit("team.member.role",id,json!({"userId":target,"role":new_role})).await?;
    }
    ok(s.team(id).await?)
});
endpoint!(remove_member,s,p:std::result::Result<Path<(Uuid,Uuid)>,PathRejection>,input:std::result::Result<Json<Expected>,JsonRejection>; {
    let (id,target)=path(p)?; let input=body(input)?; let (actor,v)=s.member(id).await?;
    let old=s.target_role(id,target).await?;
    if old=="owner" || (target!=s.user && !can_manage(&actor,&old)) {return Err(DENIED);} version(v,input.expected_version)?;
    revoke_issued(&mut s,id,target,false).await?;
    sqlx::query("DELETE FROM public.team_members WHERE team_id=$1 AND user_id=$2").bind(id).bind(target).execute(&mut *s.tx).await?;
    s.bump(id).await?; s.audit("team.member.remove",id,json!({"userId":target})).await?; empty()
});
endpoint!(transfer,s,p:std::result::Result<Path<Uuid>,PathRejection>,input:std::result::Result<Json<Transfer>,JsonRejection>; {
    let id=path(p)?; let input=body(input)?; let (actor,v)=s.member(id).await?;
    if actor!="owner" || input.user_id==s.user {return Err(DENIED);} version(v,input.expected_version)?;
    s.target_role(id,input.user_id).await?;
    let enabled:bool=sqlx::query_scalar("SELECT enabled FROM public.users WHERE id=$1").bind(input.user_id).fetch_one(&mut *s.tx).await?;
    if !enabled {return Err(DENIED);}
    // Demote first to satisfy the immediate single-owner index. Owner FK is deferred until commit.
    sqlx::query("UPDATE public.team_members SET role='admin' WHERE team_id=$1 AND user_id=$2").bind(id).bind(s.user).execute(&mut *s.tx).await?;
    sqlx::query("UPDATE public.team_members SET role='owner' WHERE team_id=$1 AND user_id=$2").bind(id).bind(input.user_id).execute(&mut *s.tx).await?;
    sqlx::query("UPDATE public.teams SET owner_id=$2,version=version+1,updated_at=now() WHERE id=$1").bind(id).bind(input.user_id).execute(&mut *s.tx).await?;
    let old=s.user; revoke_issued(&mut s,id,old,true).await?;
    s.audit("team.owner.transfer",id,json!({"userId":input.user_id})).await?; ok(s.team(id).await?)
});
async fn revoke_issued(s:&mut Session<'_>,team:Uuid,actor:Uuid,admin_only:bool)->Result<()> {
    sqlx::query("UPDATE public.team_invitations SET revoked_at=now() WHERE team_id=$1 AND created_by=$2 AND used_at IS NULL AND revoked_at IS NULL AND (NOT $3 OR role='admin')").bind(team).bind(actor).bind(admin_only).execute(&mut *s.tx).await?; Ok(())
}
