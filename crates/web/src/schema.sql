CREATE TABLE IF NOT EXISTS users (
    id BLOB PRIMARY KEY, email TEXT NOT NULL UNIQUE, username TEXT NOT NULL,
    password_hash TEXT NOT NULL, created_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS oauth_identities (
    provider TEXT NOT NULL, subject TEXT NOT NULL, user_id BLOB NOT NULL REFERENCES users(id),
    PRIMARY KEY(provider, subject)
);
CREATE TABLE IF NOT EXISTS documents (
    id BLOB PRIMARY KEY, owner_id BLOB NOT NULL REFERENCES users(id), title TEXT NOT NULL,
    revision INTEGER NOT NULL, svg_content TEXT NOT NULL, created_at TEXT NOT NULL, updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS documents_by_owner ON documents(owner_id, created_at, id);
CREATE TABLE IF NOT EXISTS versions (
    id BLOB PRIMARY KEY, document_id BLOB NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    version INTEGER NOT NULL, svg_content TEXT NOT NULL, created_at TEXT NOT NULL,
    UNIQUE(document_id, version)
);
CREATE TABLE IF NOT EXISTS shares (
    id BLOB PRIMARY KEY, document_id BLOB NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    created_by BLOB NOT NULL REFERENCES users(id), shared_with BLOB REFERENCES users(id),
    editable INTEGER NOT NULL, token TEXT NOT NULL UNIQUE, created_at TEXT NOT NULL,
    expires_at TEXT, revoked_at TEXT, last_accessed_at TEXT
);
CREATE INDEX IF NOT EXISTS shares_by_document ON shares(document_id, shared_with);
CREATE TABLE IF NOT EXISTS assets (
    id BLOB PRIMARY KEY, owner_id BLOB NOT NULL, filename TEXT NOT NULL, content_type TEXT NOT NULL,
    data BLOB NOT NULL, created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS assets_by_owner ON assets(owner_id);
CREATE TABLE IF NOT EXISTS preferences (user_id BLOB PRIMARY KEY, body TEXT NOT NULL);
