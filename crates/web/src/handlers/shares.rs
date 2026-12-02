//! Public view links and explicit per-account sharing.
use super::{account, body, identifier, store};
use crate::{
    audit::{self, AuditAction},
    auth,
    errors::ApiError,
    models::*,
};
use chrono::Utc;
use salvo::prelude::*;

#[handler]
pub async fn create_share(
    req: &mut Request,
    depot: &mut Depot,
    res: &mut Response,
) -> Result<(), ApiError> {
    let (db, user) = account(depot)?;
    let id = identifier(req, "id")?;
    if !db.owns(id, user)? {
        return Err(ApiError::not_found("Document not found"));
    }
    let input: CreateShareRequest = body(req).await?;
    if input.expires_at.is_some_and(|t| t <= Utc::now()) {
        return Err(ApiError::bad_request("expires_at must be in the future"));
    }
    let share = db.create_share(
        id,
        user,
        input.shared_with,
        input.permission,
        input.expires_at,
    )?;
    audit::record_if_available(
        depot,
        AuditAction::ShareCreated,
        Some(user),
        Some("share"),
        Some(share.id.to_string()),
        serde_json::json!({"document_id":id,"permission":share.permission,"shared_with":share.shared_with,"expires_at":share.expires_at}),
    );
    res.status_code(StatusCode::CREATED);
    res.render(Json(share));
    Ok(())
}

#[handler]
pub async fn list_shares(
    req: &mut Request,
    depot: &mut Depot,
    res: &mut Response,
) -> Result<(), ApiError> {
    let (db, user) = account(depot)?;
    let id = identifier(req, "id")?;
    if !db.owns(id, user)? {
        return Err(ApiError::not_found("Document not found"));
    }
    res.render(Json(db.get_shares(id)?));
    Ok(())
}

#[handler]
pub async fn revoke_share(
    req: &mut Request,
    depot: &mut Depot,
    res: &mut Response,
) -> Result<(), ApiError> {
    let (db, user) = account(depot)?;
    let id = identifier(req, "id")?;
    let record = db.revoke_share(id, identifier(req, "share_id")?, user)?;
    audit::record_if_available(
        depot,
        AuditAction::ShareRevoked,
        Some(user),
        Some("share"),
        Some(record.id.to_string()),
        serde_json::json!({"document_id":id}),
    );
    res.render(Json(record));
    Ok(())
}

#[handler]
pub async fn get_shared_document(
    req: &mut Request,
    depot: &mut Depot,
    res: &mut Response,
) -> Result<(), ApiError> {
    let token: String = req
        .param("token")
        .ok_or_else(|| ApiError::bad_request("Missing share token"))?;
    let actor = auth::extract_user_id(req, depot);
    let (share, doc) = store(depot)?.resolve_share(&token, actor)?;
    audit::record_if_available(
        depot,
        AuditAction::SharedDocumentAccessed,
        share.shared_with,
        Some("share"),
        Some(share.id.to_string()),
        serde_json::json!({"document_id":share.document_id,"permission":share.permission}),
    );
    res.render(Json(
        serde_json::json!({"permission":share.permission,"document":doc}),
    ));
    Ok(())
}
