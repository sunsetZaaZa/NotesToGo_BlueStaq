//! Central resource authorization. Use only a locked ACL transaction whose actor
//! was resolved from an authenticated Rauthy identity, never a request UUID.
//! The SQL evaluator is the single source of truth for Rust and RLS decisions.
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum Capability {
    Read = 1,
    Edit = 2,
    ReadHistory = 4,
    Share = 8,
    DelegateSharing = 16,
    Duplicate = 32,
    Export = 64,
    CreateChildren = 128,
    DeleteChildren = 256,
    MoveChildren = 512,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Permissions(i32);
impl Permissions {
    /// A grant requires read; delegation requires share; note flags stop at 127.
    pub fn grant(mask: i32, collection: bool) -> Option<Self> {
        let applicable = if collection { 1023 } else { 127 };
        if mask <= 0 || mask & !applicable != 0 || mask & 1 == 0 ||
            (mask & 16 != 0 && mask & 8 == 0) {
            return None;
        }
        Some(Self(mask))
    }
    pub fn bits(self) -> i32 { self.0 }
    pub fn allows(self, capability: Capability) -> bool { self.0 & capability as i32 != 0 }
    pub fn require(self, required: &[Capability]) -> Result<(), AccessError> {
        if !self.allows(Capability::Read) { return Err(AccessError::Hidden); }
        if required.iter().all(|cap| self.allows(*cap)) { Ok(()) } else { Err(AccessError::Forbidden) }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessError { Hidden, Forbidden, Unavailable }
impl From<sqlx::Error> for AccessError {
    fn from(_: sqlx::Error) -> Self { Self::Unavailable }
}
impl AccessError {
    /// Do not expose a stale version or metadata before authorization succeeds.
    pub fn http_status(self) -> u16 {
        match self { Self::Hidden => 404, Self::Forbidden => 403, Self::Unavailable => 503 }
    }
}

/// Independent valid grants may union for ordinary resource access only.
pub async fn effective(tx: &mut Transaction<'_, Postgres>, resource: Uuid) -> Result<Permissions, AccessError> {
    let mask: i32 = sqlx::query_scalar("SELECT public.acl_mask($1)")
        .bind(resource).fetch_one(&mut **tx).await?;
    Ok(Permissions(mask))
}

pub async fn require(tx: &mut Transaction<'_, Postgres>, resource: Uuid, capabilities: &[Capability]) -> Result<Permissions, AccessError> {
    let permissions = effective(tx, resource).await?;
    permissions.require(capabilities)?;
    Ok(permissions)
}

/// Never derive a delegation decision from the union returned by effective().
pub async fn require_delegation(tx: &mut Transaction<'_, Postgres>, resource: Uuid, source: Option<Uuid>, recipient: Uuid, requested: Permissions) -> Result<(), AccessError> {
    require(tx, resource, &[Capability::Share]).await?;
    let allowed: bool = sqlx::query_scalar("SELECT public.acl_can_delegate($1,$2,$3,$4)")
        .bind(resource).bind(source).bind(recipient).bind(requested.bits()).fetch_one(&mut **tx).await?;
    if allowed { Ok(()) } else { Err(AccessError::Forbidden) }
}

/// A directly shared child of a private collection must be presented as a virtual root.
pub async fn visible_parent(tx: &mut Transaction<'_, Postgres>, resource: Uuid) -> Result<Option<Uuid>, AccessError> {
    require(tx, resource, &[Capability::Read]).await?;
    Ok(sqlx::query_scalar("SELECT public.acl_visible_parent($1)").bind(resource).fetch_one(&mut **tx).await?)
}

/// A bounded internal list projection, intentionally without private parent IDs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceSummary {
    pub id: Uuid,
    pub kind: String,
    pub version: i64,
    pub parent: Option<Uuid>,
}

/// List currently visible resources in stable UUID order. Normal listing filters
/// archived rows and archived ancestors in NOTE-06/11; this is an ACL projection.
pub async fn list_visible(tx: &mut Transaction<'_, Postgres>, after: Option<Uuid>, limit: u32) -> Result<Vec<ResourceSummary>, AccessError> {
    let rows: Vec<(Uuid,String,i64,Option<Uuid>)> = sqlx::query_as(
        "SELECT id,kind,version,public.acl_visible_parent(id) FROM public.resources WHERE ($1::uuid IS NULL OR id>$1) AND (public.acl_mask(id)&1)=1 ORDER BY id LIMIT $2"
    ).bind(after).bind(i64::from(limit.clamp(1,100))).fetch_all(&mut **tx).await?;
    Ok(rows.into_iter().map(|(id,kind,version,parent)|ResourceSummary{id,kind,version,parent}).collect())
}

/// Start an ACL operation for an already provisioned identity. First
/// login provisioning still takes the exclusive lock in accounts::Session.
pub async fn begin_existing_actor<'a>(pool: &'a sqlx::PgPool, actor: &crate::authentication::Actor, write: bool) -> Result<(Transaction<'a, Postgres>, Uuid), AccessError> {
    let mut tx = crate::database::begin_acl(pool, write).await?;
    let user: Option<Uuid> = sqlx::query_scalar("SELECT id FROM public.users WHERE issuer=$1 AND subject=$2 AND enabled")
        .bind(&actor.issuer).bind(&actor.subject).fetch_optional(&mut *tx).await?;
    let user = user.ok_or(AccessError::Forbidden)?;
    crate::database::bind_actor(&mut tx,user).await?;
    Ok((tx,user))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grant_masks_are_explicit_and_kind_specific() {
        for bad in [0, -1, 2, 17, 1024, 129] { assert!(Permissions::grant(bad,false).is_none()); }
        assert!(Permissions::grant(129,true).is_some());
        let edit = Permissions::grant(3,false).unwrap();
        assert!(edit.allows(Capability::Edit));
        assert!(!edit.allows(Capability::Share));
        assert_eq!(edit.require(&[Capability::Share]),Err(AccessError::Forbidden));
        assert_eq!(Permissions(0).require(&[Capability::Read]),Err(AccessError::Hidden));
        assert_eq!(Permissions::grant(5,false).unwrap().require(&[Capability::ReadHistory, Capability::Edit]),Err(AccessError::Forbidden));
    }
}
