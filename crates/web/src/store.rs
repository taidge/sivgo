//! Transactional document, account and sharing storage. Tests use a private
//! in-memory database with the same SQL code paths as the standalone server.

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use chrono::{DateTime, Utc};
use rusqlite::{params, Connection, OptionalExtension, Row, TransactionBehavior};
use serde::Serialize;
use uuid::Uuid;

use crate::errors::ApiError;
use crate::models::*;

type Result<T> = std::result::Result<T, ApiError>;

#[derive(Clone, Debug)]
pub struct Store(Arc<Mutex<Connection>>);

#[derive(Serialize)]
pub struct DocumentSummary {
    id: Uuid,
    owner_id: Uuid,
    title: String,
    revision: i64,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    svg_content: Option<String>,
}

#[derive(Serialize)]
pub struct VersionSummary {
    id: Uuid,
    document_id: Uuid,
    version: i64,
    created_at: DateTime<Utc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    svg_content: Option<String>,
}

fn user(row: &Row<'_>) -> rusqlite::Result<User> {
    Ok(User {
        id: row.get("id")?,
        email: row.get("email")?,
        username: row.get("username")?,
        password_hash: row.get("password_hash")?,
        created_at: row.get("created_at")?,
    })
}

fn document(row: &Row<'_>) -> rusqlite::Result<Document> {
    Ok(Document {
        id: row.get("id")?,
        owner_id: row.get("owner_id")?,
        title: row.get("title")?,
        revision: row.get("revision")?,
        svg_content: row.get("svg_content")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

fn share(row: &Row<'_>) -> rusqlite::Result<DocumentShare> {
    Ok(DocumentShare {
        id: row.get("id")?,
        document_id: row.get("document_id")?,
        created_by: row.get("created_by")?,
        shared_with: row.get("shared_with")?,
        permission: if row.get("editable")? {
            SharePermission::Edit
        } else {
            SharePermission::View
        },
        token: row.get("token")?,
        created_at: row.get("created_at")?,
        expires_at: row.get("expires_at")?,
        revoked_at: row.get("revoked_at")?,
        last_accessed_at: row.get("last_accessed_at")?,
    })
}

fn missing() -> ApiError {
    ApiError::not_found("Document not found")
}

impl Store {
    pub const MAX_DOCUMENTS_PER_USER: usize = 500;
    pub const MAX_VERSIONS_PER_DOCUMENT: usize = 50;

    pub fn new() -> Self {
        Self::open(":memory:").expect("initialize private SQLite database")
    }

    pub fn open(path: impl AsRef<Path>) -> rusqlite::Result<Self> {
        let mut db = Connection::open(path)?;
        db.busy_timeout(Duration::from_secs(5))?;
        db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL;")?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(include_str!("schema.sql"))?;
        tx.commit()?;
        Ok(Self(Arc::new(Mutex::new(db))))
    }

    pub(crate) fn connection(&self) -> MutexGuard<'_, Connection> {
        self.0.lock().unwrap_or_else(|error| error.into_inner())
    }

    fn insert_user(db: &Connection, email: &str, username: &str, hash: &str) -> Result<User> {
        db.query_row(
            "INSERT INTO users VALUES (?1,?2,?3,?4,?5)
            ON CONFLICT(email) DO NOTHING RETURNING *",
            params![Uuid::new_v4(), email, username, hash, Utc::now()],
            user,
        )
        .optional()?
        .ok_or_else(|| ApiError::conflict("Email already registered"))
    }

    pub fn create_user(&self, email: &str, username: &str, hash: &str) -> Result<User> {
        Self::insert_user(&self.connection(), email, username, hash)
    }

    pub fn find_user_by_email(&self, email: &str) -> Result<Option<User>> {
        Ok(self
            .connection()
            .query_row("SELECT * FROM users WHERE email=?1", [email], user)
            .optional()?)
    }

    fn oauth_user(
        db: &Connection,
        provider: &str,
        subject: &str,
    ) -> rusqlite::Result<Option<User>> {
        db.query_row(
            "SELECT users.* FROM users JOIN oauth_identities ON users.id=user_id
            WHERE provider=?1 AND subject=?2",
            [provider, subject],
            user,
        )
        .optional()
    }

    pub fn find_user_by_oauth_identity(
        &self,
        provider: &str,
        subject: &str,
    ) -> Result<Option<User>> {
        Ok(Self::oauth_user(&self.connection(), provider, subject)?)
    }

    pub fn get_or_create_oauth_user(
        &self,
        provider: &str,
        subject: &str,
        email: &str,
        name: &str,
        hash: &str,
    ) -> Result<User> {
        let mut db = self.connection();
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        if let Some(existing) = Self::oauth_user(&tx, provider, subject)? {
            return Ok(existing);
        }
        let new = Self::insert_user(&tx, email, name, hash)?;
        tx.execute(
            "INSERT INTO oauth_identities VALUES (?1,?2,?3)",
            params![provider, subject, new.id],
        )?;
        tx.commit()?;
        Ok(new)
    }

    pub fn create_document(&self, owner: Uuid, title: &str, content: &str) -> Result<Document> {
        let mut db = self.connection();
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let count: i64 = tx.query_row(
            "SELECT count(*) FROM documents WHERE owner_id=?1",
            [owner],
            |r| r.get(0),
        )?;
        if count >= Self::MAX_DOCUMENTS_PER_USER as i64 {
            return Err(ApiError::bad_request("Document limit reached"));
        }
        let doc = tx.query_row(
            "INSERT INTO documents (id,owner_id,title,revision,svg_content,created_at,updated_at)
            VALUES (?1,?2,?3,1,?4,?5,?5) RETURNING *",
            params![Uuid::new_v4(), owner, title, content, Utc::now()],
            document,
        )?;
        Self::snapshot(&tx, &doc)?;
        tx.commit()?;
        Ok(doc)
    }

    fn snapshot(db: &Connection, doc: &Document) -> rusqlite::Result<()> {
        db.execute(
            "INSERT INTO versions VALUES (?1,?2,?3,?4,?5)",
            params![
                Uuid::new_v4(),
                doc.id,
                doc.revision,
                doc.svg_content,
                doc.updated_at
            ],
        )?;
        db.execute(
            "DELETE FROM versions WHERE document_id=?1 AND version NOT IN
            (SELECT version FROM versions WHERE document_id=?1 ORDER BY version DESC LIMIT ?2)",
            params![doc.id, Self::MAX_VERSIONS_PER_DOCUMENT as i64],
        )?;
        Ok(())
    }

    pub fn get_document(&self, id: Uuid, actor: Uuid) -> Result<Option<Document>> {
        Ok(self
            .connection()
            .query_row(
                "SELECT * FROM documents WHERE id=?1 AND
                 (owner_id=?2 OR EXISTS (SELECT 1 FROM shares WHERE document_id=?1 AND shared_with=?2
                  AND revoked_at IS NULL AND (expires_at IS NULL OR expires_at>?3)))",
                params![id, actor, Utc::now()],
                document,
            )
            .optional()?)
    }

    pub fn owns(&self, id: Uuid, actor: Uuid) -> Result<bool> {
        Ok(self.connection().query_row(
            "SELECT EXISTS(SELECT 1 FROM documents WHERE id=?1 AND owner_id=?2)",
            params![id, actor],
            |row| row.get(0),
        )?)
    }

    pub fn update_document(
        &self,
        id: Uuid,
        actor: Uuid,
        update: &UpdateDocumentRequest,
    ) -> Result<Document> {
        // An immediate transaction also serializes independent server processes.
        let mut db = self.connection();
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let revision: i64 = tx
            .query_row(
                "SELECT revision FROM documents WHERE id=?1 AND
            (owner_id=?2 OR EXISTS(SELECT 1 FROM shares WHERE document_id=?1 AND shared_with=?2
            AND editable AND revoked_at IS NULL AND (expires_at IS NULL OR expires_at>?3)))",
                params![id, actor, Utc::now()],
                |row| row.get(0),
            )
            .optional()?
            .ok_or_else(missing)?;
        let base = update.base_revision.ok_or_else(|| ApiError {
            status: 428,
            error: "base_revision is required; fetch the document before saving".into(),
        })?;
        if base != revision {
            return Err(ApiError::conflict(format!(
                "Document has revision {revision}; reload before saving"
            )));
        }
        let doc = tx.query_row(
            "UPDATE documents SET title=coalesce(?2,title), svg_content=coalesce(?3,svg_content),
            revision=revision+1, updated_at=?4 WHERE id=?1 RETURNING *",
            params![id, update.title, update.svg_content, Utc::now()],
            document,
        )?;
        Self::snapshot(&tx, &doc)?;
        tx.commit()?;
        Ok(doc)
    }

    pub fn delete_document(&self, id: Uuid, owner: Uuid) -> Result<()> {
        if self.connection().execute(
            "DELETE FROM documents WHERE id=?1 AND owner_id=?2",
            params![id, owner],
        )? == 0
        {
            return Err(missing());
        }
        Ok(())
    }

    pub fn list_documents(
        &self,
        owner: Uuid,
        limit: u32,
        offset: u32,
        full: bool,
    ) -> Result<Vec<DocumentSummary>> {
        let db = self.connection();
        let mut stmt = db.prepare(
            "SELECT id, owner_id, title, revision, created_at, updated_at,
                    CASE WHEN ?4 THEN svg_content END FROM documents
             WHERE owner_id=?1 ORDER BY created_at, id LIMIT ?2 OFFSET ?3",
        )?;
        let rows = stmt.query_map(params![owner, limit, offset, full], |r| {
            Ok(DocumentSummary {
                id: r.get(0)?,
                owner_id: r.get(1)?,
                title: r.get(2)?,
                revision: r.get(3)?,
                created_at: r.get(4)?,
                updated_at: r.get(5)?,
                svg_content: r.get(6)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn list_versions(
        &self,
        id: Uuid,
        owner: Uuid,
        limit: u32,
        offset: u32,
        full: bool,
    ) -> Result<Vec<VersionSummary>> {
        if !self.owns(id, owner)? {
            return Err(missing());
        }
        let db = self.connection();
        let mut stmt = db.prepare(
            "SELECT id, document_id, version, created_at, CASE WHEN ?4 THEN svg_content END
            FROM versions WHERE document_id=?1 ORDER BY version LIMIT ?2 OFFSET ?3",
        )?;
        let rows = stmt.query_map(params![id, limit, offset, full], |r| {
            Ok(VersionSummary {
                id: r.get(0)?,
                document_id: r.get(1)?,
                version: r.get(2)?,
                created_at: r.get(3)?,
                svg_content: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn get_version(&self, id: Uuid, owner: Uuid, version: i64) -> Result<DocumentVersion> {
        self.connection()
            .query_row(
                "SELECT v.* FROM versions v JOIN documents d ON d.id=v.document_id
            WHERE d.id=?1 AND d.owner_id=?2 AND v.version=?3",
                params![id, owner, version],
                |r| {
                    Ok(DocumentVersion {
                        id: r.get("id")?,
                        document_id: r.get("document_id")?,
                        version: r.get("version")?,
                        svg_content: r.get("svg_content")?,
                        created_at: r.get("created_at")?,
                    })
                },
            )
            .optional()?
            .ok_or_else(|| ApiError::not_found("Version not found"))
    }

    pub fn create_share(
        &self,
        id: Uuid,
        owner: Uuid,
        target: Option<Uuid>,
        permission: SharePermission,
        expiry: Option<DateTime<Utc>>,
    ) -> Result<DocumentShare> {
        if target.is_none() && permission == SharePermission::Edit {
            return Err(ApiError::bad_request("Edit shares require a recipient"));
        }
        let mut db = self.connection();
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        if let Some(target) = target {
            let exists: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM users WHERE id=?1)",
                [target],
                |r| r.get(0),
            )?;
            if !exists {
                return Err(ApiError::bad_request("Unknown share recipient"));
            }
        }
        let result = tx.query_row(
            "INSERT INTO shares (id, document_id, created_by, shared_with, editable, token, created_at, expires_at)
             SELECT ?1, id, owner_id, ?4, ?5, ?6, ?7, ?8 FROM documents WHERE id=?2 AND owner_id=?3
             RETURNING *",
            params![Uuid::new_v4(), id, owner, target, permission == SharePermission::Edit,
                    Uuid::new_v4().to_string(), Utc::now(), expiry],
            share,
        ).optional()?.ok_or_else(missing)?;
        tx.commit()?;
        Ok(result)
    }

    pub fn get_shares(&self, id: Uuid) -> Result<Vec<DocumentShare>> {
        let db = self.connection();
        let mut stmt =
            db.prepare("SELECT * FROM shares WHERE document_id=?1 ORDER BY created_at,id")?;
        let rows = stmt.query_map([id], share)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn resolve_share(
        &self,
        token: &str,
        actor: Option<Uuid>,
    ) -> Result<(DocumentShare, Document)> {
        let mut db = self.connection();
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let share = tx
            .query_row(
                "UPDATE shares SET last_accessed_at=?1
             WHERE token=?2 AND revoked_at IS NULL AND (expires_at IS NULL OR expires_at>?1)
             AND (shared_with IS NULL OR shared_with=?3) RETURNING *",
                params![Utc::now(), token, actor],
                share,
            )
            .optional()?
            .ok_or_else(|| ApiError::not_found("Share not found"))?;
        let doc = tx.query_row(
            "SELECT * FROM documents WHERE id=?1",
            [share.document_id],
            document,
        )?;
        tx.commit()?;
        Ok((share, doc))
    }

    pub fn revoke_share(&self, id: Uuid, share_id: Uuid, owner: Uuid) -> Result<DocumentShare> {
        self.connection()
            .query_row(
                "UPDATE shares SET revoked_at=coalesce(revoked_at,?1)
            WHERE id=?2 AND document_id=?3 AND created_by=?4 RETURNING *",
                params![Utc::now(), share_id, id, owner],
                share,
            )
            .optional()?
            .ok_or_else(|| ApiError::not_found("Share not found"))
    }
}

impl Default for Store {
    fn default() -> Self {
        Self::new()
    }
}
