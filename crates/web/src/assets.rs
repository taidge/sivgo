//! Asset upload and download management.

use crate::store::Store;
use chrono::{DateTime, Utc};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

/// A stored binary asset (image, font, etc.).
#[derive(Debug, Clone)]
pub struct Asset {
    pub id: Uuid,
    pub owner_id: Uuid,
    pub filename: String,
    pub content_type: String,
    pub size_bytes: u64,
    /// The raw binary data.
    pub data: Vec<u8>,
    pub created_at: DateTime<Utc>,
}

/// Binary asset payload for authenticated downloads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetDownload {
    pub owner_id: Uuid,
    pub filename: String,
    pub content_type: String,
    pub data: Vec<u8>,
}

/// Lightweight metadata for an asset, suitable for API responses.
///
/// Does *not* contain the binary data itself.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AssetInfo {
    pub id: Uuid,
    pub filename: String,
    pub content_type: String,
    pub size_bytes: u64,
    pub created_at: DateTime<Utc>,
    /// Download URL for the asset (relative to the API root).
    pub url: String,
}

impl AssetInfo {
    /// Build an `AssetInfo` from a full `Asset`, generating the download URL.
    pub fn from_asset(asset: &Asset) -> Self {
        Self {
            id: asset.id,
            filename: asset.filename.clone(),
            content_type: asset.content_type.clone(),
            size_bytes: asset.size_bytes,
            created_at: asset.created_at,
            url: format!("/api/v1/assets/{}", asset.id),
        }
    }
}

// ---------------------------------------------------------------------------
// Store
// ---------------------------------------------------------------------------

/// Asset storage sharing the document database.
#[derive(Clone, Debug, Default)]
pub struct AssetStore(Store);

impl From<Store> for AssetStore {
    fn from(db: Store) -> Self {
        Self(db)
    }
}

impl AssetStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn upload_asset(
        &self,
        owner: Uuid,
        filename: &str,
        content_type: &str,
        data: Vec<u8>,
    ) -> rusqlite::Result<AssetInfo> {
        let asset = Asset {
            id: Uuid::new_v4(),
            owner_id: owner,
            filename: filename.to_owned(),
            content_type: content_type.to_owned(),
            size_bytes: data.len() as u64,
            data,
            created_at: Utc::now(),
        };
        self.0.connection().execute("INSERT INTO assets (id,owner_id,filename,content_type,data,created_at) VALUES (?1,?2,?3,?4,?5,?6)",
            params![asset.id,owner,filename,content_type,&asset.data,asset.created_at])?;
        Ok(AssetInfo::from_asset(&asset))
    }

    pub fn download_asset(&self, id: Uuid, owner: Uuid) -> rusqlite::Result<Option<AssetDownload>> {
        self.0
            .connection()
            .query_row(
                "SELECT filename,content_type,data FROM assets WHERE id=?1 AND owner_id=?2",
                params![id, owner],
                |r| {
                    Ok(AssetDownload {
                        owner_id: owner,
                        filename: r.get(0)?,
                        content_type: r.get(1)?,
                        data: r.get(2)?,
                    })
                },
            )
            .optional()
    }

    pub fn list_assets(&self, owner: Uuid) -> rusqlite::Result<Vec<AssetInfo>> {
        let db = self.0.connection();
        let mut stmt=db.prepare("SELECT id, filename, content_type, length(data), created_at FROM assets WHERE owner_id=?1 ORDER BY created_at,id")?;
        let rows = stmt.query_map([owner], |r| {
            let id: Uuid = r.get(0)?;
            Ok(AssetInfo {
                id,
                filename: r.get(1)?,
                content_type: r.get(2)?,
                size_bytes: u64::from(r.get::<_, u32>(3)?),
                created_at: r.get(4)?,
                url: format!("/api/v1/assets/{id}"),
            })
        })?;
        rows.collect()
    }

    pub fn delete_asset(&self, id: Uuid, owner: Uuid) -> rusqlite::Result<bool> {
        Ok(self.0.connection().execute(
            "DELETE FROM assets WHERE id=?1 AND owner_id=?2",
            params![id, owner],
        )? > 0)
    }
}

// ======================================================================
// Tests
// ======================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upload_and_download_asset() {
        let store = AssetStore::new();
        let owner = Uuid::new_v4();
        let data = b"hello world".to_vec();
        let info = store
            .upload_asset(owner, "test.txt", "text/plain", data.clone())
            .unwrap();

        assert_eq!(info.filename, "test.txt");
        assert_eq!(info.content_type, "text/plain");
        assert_eq!(info.size_bytes, 11);
        assert!(info.url.contains(&info.id.to_string()));

        let download = store
            .download_asset(info.id, owner)
            .unwrap()
            .expect("should exist");
        assert_eq!(download.data, data);
        assert_eq!(download.content_type, "text/plain");
        assert_eq!(download.filename, "test.txt");
        assert_eq!(download.owner_id, owner);
    }

    #[test]
    fn download_nonexistent_returns_none() {
        let store = AssetStore::new();
        assert!(store
            .download_asset(Uuid::new_v4(), Uuid::new_v4())
            .unwrap()
            .is_none());
    }

    #[test]
    fn delete_asset_ok_and_err() {
        let store = AssetStore::new();
        let owner = Uuid::new_v4();
        let info = store
            .upload_asset(owner, "a.png", "image/png", vec![1, 2, 3])
            .unwrap();

        assert!(store.delete_asset(info.id, owner).unwrap());
        assert!(store.download_asset(info.id, owner).unwrap().is_none());

        // The row has already been deleted.
        assert!(!store.delete_asset(info.id, owner).unwrap());
    }

    #[test]
    fn list_assets_filters_by_owner() {
        let store = AssetStore::new();
        let user1 = Uuid::new_v4();
        let user2 = Uuid::new_v4();

        store
            .upload_asset(user1, "a.png", "image/png", vec![1])
            .unwrap();
        store
            .upload_asset(user2, "b.png", "image/png", vec![2])
            .unwrap();
        store
            .upload_asset(user1, "c.png", "image/png", vec![3])
            .unwrap();

        let user1_assets = store.list_assets(user1).unwrap();
        assert_eq!(user1_assets.len(), 2);
        for a in &user1_assets {
            assert!(a.url.starts_with("/api/v1/assets/"));
        }

        let user2_assets = store.list_assets(user2).unwrap();
        assert_eq!(user2_assets.len(), 1);
        assert_eq!(user2_assets[0].filename, "b.png");
    }

    #[test]
    fn asset_info_has_correct_url() {
        let asset = Asset {
            id: Uuid::parse_str("550e8400-e29b-41d4-a716-446655440000").unwrap(),
            owner_id: Uuid::new_v4(),
            filename: "test.svg".into(),
            content_type: "image/svg+xml".into(),
            size_bytes: 256,
            data: vec![0; 256],
            created_at: Utc::now(),
        };
        let info = AssetInfo::from_asset(&asset);
        assert_eq!(
            info.url,
            "/api/v1/assets/550e8400-e29b-41d4-a716-446655440000"
        );
    }
}
