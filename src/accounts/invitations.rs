use super::*;

#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(super) struct Create { target_user_id:Option<Uuid>, email:Option<String>, role:String, expires_in_seconds:Option<i64> }
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(super) struct Accept { token:String }

endpoint!(create,s,p:std::result::Result<Path<Uuid>,PathRejection>,input:std::result::Result<Json<Create>,JsonRejection>; {
    let id=path(p)?; let input=body(input)?; let (actor,_)=s.member(id).await?;
    let role=role(&input.role)?; if !can_manage(&actor,role) {return Err(DENIED);}
    let expires=input.expires_in_seconds.unwrap_or(86400); if !(60..=604800).contains(&expires) {return Err(BAD);}
    if input.target_user_id.is_some()==input.email.is_some() {return Err(BAD);}
    let email=input.email.map(|e|{
        if e.len()>320 || e.matches('@').count()!=1 || e.starts_with('@') || e.ends_with('@') || e.chars().any(|c|c.is_whitespace()||c.is_control()) {Err(BAD)} else {Ok(e)}
    }).transpose()?;
    if let Some(user)=input.target_user_id {
        let eligible:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM public.users u WHERE u.id=$1 AND u.enabled AND NOT EXISTS(SELECT 1 FROM public.team_members m WHERE m.team_id=$2 AND m.user_id=u.id))").bind(user).bind(id).fetch_one(&mut *s.tx).await?;
        if !eligible {return Err(INVALID_INVITE);}
    }
    // Two OS-random UUIDv4 values provide 244 random bits. Return once; persist only SHA-256.
    let token=format!("{}{}",Uuid::new_v4().simple(),Uuid::new_v4().simple());
    let mut invite:Value=sqlx::query_scalar("INSERT INTO public.team_invitations(team_id,created_by,target_user_id,target_email,token_hash,role,expires_at) VALUES($1,$2,$3,$4,sha256(convert_to($5,'UTF8')),$6,now()+make_interval(secs=>$7::float8)) RETURNING jsonb_build_object('id',id,'teamId',team_id,'targetUserId',target_user_id,'email',target_email,'role',role,'expiresAt',expires_at)")
        .bind(id).bind(s.user).bind(input.target_user_id).bind(email).bind(&token).bind(role).bind(expires as f64).fetch_one(&mut *s.tx).await?;
    s.audit("team.invitation.create",id,json!({"invitationId":invite["id"],"role":role})).await?;
    invite["token"]=json!(token); created(invite)
});
endpoint!(list,s,p:std::result::Result<Path<Uuid>,PathRejection>,input:std::result::Result<Query<Page>,QueryRejection>; {
    let id=path(p)?; let (actor,_)=s.member(id).await?; if !matches!(actor.as_str(),"owner"|"admin") {return Err(DENIED);}
    let page=query(input)?; let n=page.size()?;
    let rows=sqlx::query_scalar::<_,Value>("SELECT jsonb_build_object('id',id,'teamId',team_id,'createdBy',created_by,'targetUserId',target_user_id,'email',target_email,'role',role,'expiresAt',expires_at,'usedAt',used_at,'revokedAt',revoked_at) FROM public.team_invitations WHERE team_id=$1 AND ($2::uuid IS NULL OR id>$2) AND ($3='owner' OR role='member') ORDER BY id LIMIT $4")
        .bind(id).bind(page.after).bind(actor).bind(n+1).fetch_all(&mut *s.tx).await?;
    ok(paginated(rows,n,"id"))
});
endpoint!(revoke,s,p:std::result::Result<Path<(Uuid,Uuid)>,PathRejection>; {
    let (team,invite)=path(p)?; let (actor,_)=s.member(team).await?;
    if !matches!(actor.as_str(),"owner"|"admin") {return Err(DENIED);}
    let role:String=sqlx::query_scalar("SELECT role FROM public.team_invitations WHERE team_id=$1 AND id=$2 AND used_at IS NULL AND revoked_at IS NULL").bind(team).bind(invite).fetch_optional(&mut *s.tx).await?.ok_or(MISSING)?;
    if !can_manage(&actor,&role) {return Err(DENIED);}
    sqlx::query("UPDATE public.team_invitations SET revoked_at=now() WHERE id=$1").bind(invite).execute(&mut *s.tx).await?;
    s.audit("team.invitation.revoke",team,json!({"invitationId":invite})).await?; empty()
});
endpoint!(accept,s,input:std::result::Result<Json<Accept>,JsonRejection>; {
    let input=body(input)?;
    if input.token.len()!=64 || !input.token.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b)) {return Err(INVALID_INVITE);}
    // Match against the currently authenticated, verified claim, never a stored profile or request email.
    // Issuer must still hold authority; expired/replayed/revoked/wrong-target tokens are indistinguishable.
    let row:Option<(Uuid,Uuid,String)>=sqlx::query_as("SELECT i.id,i.team_id,i.role FROM public.team_invitations i JOIN public.team_members m ON m.team_id=i.team_id AND m.user_id=i.created_by JOIN public.users u ON u.id=i.created_by WHERE i.token_hash=sha256(convert_to($1,'UTF8')) AND i.used_at IS NULL AND i.revoked_at IS NULL AND i.expires_at>clock_timestamp() AND u.enabled AND (m.role='owner' OR (m.role='admin' AND i.role='member')) AND (i.target_user_id=$2 OR (i.target_email IS NOT NULL AND i.target_email=$3)) AND NOT EXISTS(SELECT 1 FROM public.team_members t WHERE t.team_id=i.team_id AND t.user_id=$2)")
        .bind(&input.token).bind(s.user).bind(&s.email).fetch_optional(&mut *s.tx).await?;
    let (invite,team,role)=row.ok_or(INVALID_INVITE)?;
    let used=sqlx::query("UPDATE public.team_invitations SET used_at=clock_timestamp() WHERE id=$1 AND used_at IS NULL AND revoked_at IS NULL AND expires_at>clock_timestamp()").bind(invite).execute(&mut *s.tx).await?;
    if used.rows_affected()!=1 {return Err(INVALID_INVITE);}
    sqlx::query("INSERT INTO public.team_members(team_id,user_id,role) VALUES($1,$2,$3)").bind(team).bind(s.user).bind(&role).execute(&mut *s.tx).await?;
    s.bump(team).await?; s.audit("team.invitation.accept",team,json!({"invitationId":invite,"role":role})).await?;
    ok(s.team(team).await?)
});
