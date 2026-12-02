//! User preferences synchronisation.
//!
//! Stores per-user editor preferences in SQLite so they can be synced
//! across devices.  Supports full replacement and partial (merge) updates.

use crate::{errors::ApiError, store::Store};
use rusqlite::{params, OptionalExtension, TransactionBehavior};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// The full set of user-configurable editor preferences.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserPreferences {
    pub theme: String,
    pub default_unit: String,
    pub grid_visible: bool,
    pub guides_visible: bool,
    pub snap_enabled: bool,
    pub autosave_interval: u64,
    pub recent_colors: Vec<String>,
    pub custom_shortcuts: Vec<(String, String)>,
}

impl Default for UserPreferences {
    fn default() -> Self {
        Self {
            theme: "light".to_string(),
            default_unit: "px".to_string(),
            grid_visible: true,
            guides_visible: true,
            snap_enabled: true,
            autosave_interval: 30,
            recent_colors: Vec::new(),
            custom_shortcuts: Vec::new(),
        }
    }
}

/// Preferences keyed by user id in the shared database.
#[derive(Debug, Clone, Default)]
pub struct PreferencesStore(Store);

impl From<Store> for PreferencesStore {
    fn from(db: Store) -> Self {
        Self(db)
    }
}

impl PreferencesStore {
    pub fn new() -> Self {
        Self::default()
    }

    fn load(db: &rusqlite::Connection, id: Uuid) -> Result<Option<UserPreferences>, ApiError> {
        let text: Option<String> = db
            .query_row("SELECT body FROM preferences WHERE user_id=?1", [id], |r| {
                r.get(0)
            })
            .optional()?;
        text.map(|value| {
            serde_json::from_str(&value)
                .map_err(|_| ApiError::internal("Invalid stored preferences"))
        })
        .transpose()
    }

    pub fn get(&self, id: Uuid) -> Result<Option<UserPreferences>, ApiError> {
        Self::load(&self.0.connection(), id)
    }

    fn save(db: &rusqlite::Connection, id: Uuid, prefs: &UserPreferences) -> Result<(), ApiError> {
        let value = serde_json::to_value(prefs)
            .map_err(|_| ApiError::internal("Cannot encode preferences"))?;
        db.execute(
            "INSERT INTO preferences VALUES (?1, ?2)
             ON CONFLICT(user_id) DO UPDATE SET body=excluded.body",
            params![id, value],
        )?;
        Ok(())
    }

    pub fn set(&self, id: Uuid, prefs: &UserPreferences) -> Result<(), ApiError> {
        Self::save(&self.0.connection(), id, prefs)
    }

    pub fn merge(&self, id: Uuid, partial: serde_json::Value) -> Result<UserPreferences, ApiError> {
        let fields = partial
            .as_object()
            .ok_or_else(|| ApiError::bad_request("Expected an object"))?;
        let mut db = self.0.connection();
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let current = Self::load(&tx, id)?.unwrap_or_default();
        let mut base = serde_json::to_value(current)
            .map_err(|_| ApiError::internal("Cannot encode preferences"))?;
        for (key, value) in fields {
            base[key] = value.clone();
        }
        let merged = serde_json::from_value(base)
            .map_err(|e| ApiError::bad_request(format!("Invalid preferences: {e}")))?;
        Self::save(&tx, id, &merged)?;
        tx.commit()?;
        Ok(merged)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_returns_none_for_unknown_user() {
        let store = PreferencesStore::new();
        assert!(store.get(Uuid::new_v4()).unwrap().is_none());
    }

    #[test]
    fn set_and_get_roundtrip() {
        let store = PreferencesStore::new();
        let user_id = Uuid::new_v4();
        let prefs = UserPreferences {
            theme: "dark".to_string(),
            default_unit: "mm".to_string(),
            grid_visible: false,
            guides_visible: true,
            snap_enabled: false,
            autosave_interval: 60,
            recent_colors: vec!["#ff0000".to_string()],
            custom_shortcuts: vec![("Ctrl+S".to_string(), "save".to_string())],
        };
        store.set(user_id, &prefs).unwrap();

        let got = store.get(user_id).unwrap().expect("should exist");
        assert_eq!(got.theme, "dark");
        assert_eq!(got.default_unit, "mm");
        assert!(!got.grid_visible);
        assert_eq!(got.autosave_interval, 60);
        assert_eq!(got.recent_colors, vec!["#ff0000".to_string()]);
    }

    #[test]
    fn merge_updates_only_specified_fields() {
        let store = PreferencesStore::new();
        let user_id = Uuid::new_v4();
        // Start with defaults.
        store.set(user_id, &UserPreferences::default()).unwrap();

        let partial = serde_json::json!({
            "theme": "dark",
            "autosave_interval": 120
        });
        store.merge(user_id, partial).unwrap();

        let got = store.get(user_id).unwrap().unwrap();
        assert_eq!(got.theme, "dark");
        assert_eq!(got.autosave_interval, 120);
        // Unchanged fields keep their defaults.
        assert!(got.grid_visible);
        assert_eq!(got.default_unit, "px");
    }
}
