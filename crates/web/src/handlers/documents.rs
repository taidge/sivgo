//! Document content, revisions and metadata listings.
use super::{account, body, identifier};
use crate::{
    audit::{self, AuditAction},
    errors::ApiError,
    models::*,
};
use salvo::prelude::*;

const MAX_DOCUMENT_SVG_BYTES: usize = 16 * 1024 * 1024;

fn validate(title: Option<&str>, svg: Option<&str>) -> Result<(), ApiError> {
    if title.is_some_and(|s| s.trim().is_empty()) {
        return Err(ApiError::bad_request("title is required"));
    }
    if svg.is_some_and(|s| s.len() > MAX_DOCUMENT_SVG_BYTES) {
        return Err(ApiError::bad_request("svg_content exceeds 16 MiB limit"));
    }
    Ok(())
}

fn page(req: &Request) -> Result<(u32, u32, bool), ApiError> {
    fn parameter<T: std::str::FromStr>(
        req: &Request,
        key: &str,
        default: T,
    ) -> Result<T, ApiError> {
        req.queries()
            .get(key)
            .map(|value| {
                value
                    .parse()
                    .map_err(|_| ApiError::bad_request(format!("Invalid {key}")))
            })
            .unwrap_or(Ok(default))
    }
    let limit = parameter(req, "limit", 50)?;
    if !(1..=100).contains(&limit) {
        return Err(ApiError::bad_request("limit must be 1..100"));
    }
    Ok((
        limit,
        parameter(req, "offset", 0)?,
        parameter(req, "include_content", false)?,
    ))
}

#[handler]
pub async fn list_documents(
    req: &mut Request,
    depot: &mut Depot,
    res: &mut Response,
) -> Result<(), ApiError> {
    let (db, user) = account(depot)?;
    let (limit, offset, full) = page(req)?;
    res.render(Json(db.list_documents(user, limit, offset, full)?));
    Ok(())
}

#[handler]
pub async fn create_document(
    req: &mut Request,
    depot: &mut Depot,
    res: &mut Response,
) -> Result<(), ApiError> {
    let (db, user) = account(depot)?;
    let input: CreateDocumentRequest = body(req).await?;
    validate(Some(&input.title), input.svg_content.as_deref())?;
    let svg = input
        .svg_content
        .as_deref()
        .unwrap_or(r#"<svg xmlns="http://www.w3.org/2000/svg" width="800" height="600"></svg>"#);
    let doc = db.create_document(user, &input.title, svg)?;
    audit::record_if_available(
        depot,
        AuditAction::DocumentCreated,
        Some(user),
        Some("document"),
        Some(doc.id.to_string()),
        serde_json::json!({"title":doc.title}),
    );
    res.status_code(StatusCode::CREATED);
    res.render(Json(doc));
    Ok(())
}

#[handler]
pub async fn get_document(
    req: &mut Request,
    depot: &mut Depot,
    res: &mut Response,
) -> Result<(), ApiError> {
    let (db, user) = account(depot)?;
    let doc = db
        .get_document(identifier(req, "id")?, user)?
        .ok_or_else(|| ApiError::not_found("Document not found"))?;
    res.render(Json(doc));
    Ok(())
}

#[handler]
pub async fn update_document(
    req: &mut Request,
    depot: &mut Depot,
    res: &mut Response,
) -> Result<(), ApiError> {
    let (db, user) = account(depot)?;
    let input: UpdateDocumentRequest = body(req).await?;
    validate(input.title.as_deref(), input.svg_content.as_deref())?;
    let doc = db.update_document(identifier(req, "id")?, user, &input)?;
    audit::record_if_available(
        depot,
        AuditAction::DocumentUpdated,
        Some(user),
        Some("document"),
        Some(doc.id.to_string()),
        serde_json::json!({"title_changed":input.title.is_some(),"svg_changed":input.svg_content.is_some(),"revision":doc.revision}),
    );
    res.render(Json(doc));
    Ok(())
}

#[handler]
pub async fn delete_document(
    req: &mut Request,
    depot: &mut Depot,
    res: &mut Response,
) -> Result<(), ApiError> {
    let (db, user) = account(depot)?;
    let id = identifier(req, "id")?;
    db.delete_document(id, user)?;
    audit::record_if_available(
        depot,
        AuditAction::DocumentDeleted,
        Some(user),
        Some("document"),
        Some(id.to_string()),
        serde_json::json!({}),
    );
    res.status_code(StatusCode::NO_CONTENT);
    Ok(())
}

#[handler]
pub async fn list_versions(
    req: &mut Request,
    depot: &mut Depot,
    res: &mut Response,
) -> Result<(), ApiError> {
    let (db, user) = account(depot)?;
    let (limit, offset, full) = page(req)?;
    res.render(Json(db.list_versions(
        identifier(req, "id")?,
        user,
        limit,
        offset,
        full,
    )?));
    Ok(())
}

#[handler]
pub async fn get_version(
    req: &mut Request,
    depot: &mut Depot,
    res: &mut Response,
) -> Result<(), ApiError> {
    let (db, user) = account(depot)?;
    let version = req
        .param("version")
        .ok_or_else(|| ApiError::bad_request("Invalid version number"))?;
    res.render(Json(db.get_version(
        identifier(req, "id")?,
        user,
        version,
    )?));
    Ok(())
}
