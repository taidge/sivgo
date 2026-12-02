//! User preferences handlers.

use salvo::prelude::*;

use crate::audit::{self, AuditAction};
use crate::errors::ApiError;
use crate::preferences::{PreferencesStore, UserPreferences};

/// `GET /api/v1/preferences`
///
/// Returns the preferences for the authenticated user, or defaults if none
/// have been saved yet.
#[handler]
pub async fn get_preferences(depot: &mut Depot, res: &mut Response) -> Result<(), ApiError> {
    let (db, user_id) = super::account(depot)?;
    let store = PreferencesStore::from(db.clone());

    let prefs = store.get(user_id)?.unwrap_or_default();
    res.render(Json(prefs));
    Ok(())
}

/// `PUT /api/v1/preferences`
///
/// Replaces the full preferences for the authenticated user.
#[handler]
pub async fn set_preferences(
    req: &mut Request,
    depot: &mut Depot,
    res: &mut Response,
) -> Result<(), ApiError> {
    let (db, user_id) = super::account(depot)?;
    let store = PreferencesStore::from(db.clone());

    let prefs: UserPreferences = super::body(req).await?;

    store.set(user_id, &prefs)?;
    audit::record_if_available(
        depot,
        AuditAction::PreferencesUpdated,
        Some(user_id),
        Some("preferences"),
        Some(user_id.to_string()),
        serde_json::json!({ "mode": "replace" }),
    );
    res.render(Json(prefs));
    Ok(())
}

/// `PATCH /api/v1/preferences`
///
/// Merges a partial JSON object into the existing preferences.
#[handler]
pub async fn merge_preferences(
    req: &mut Request,
    depot: &mut Depot,
    res: &mut Response,
) -> Result<(), ApiError> {
    let (db, user_id) = super::account(depot)?;
    let store = PreferencesStore::from(db.clone());

    let partial: serde_json::Value = super::body(req).await?;

    let prefs = store.merge(user_id, partial)?;
    audit::record_if_available(
        depot,
        AuditAction::PreferencesUpdated,
        Some(user_id),
        Some("preferences"),
        Some(user_id.to_string()),
        serde_json::json!({ "mode": "merge" }),
    );

    res.render(Json(prefs));
    Ok(())
}
