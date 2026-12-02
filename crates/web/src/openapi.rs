//! OpenAPI 3.0 documentation generator.
//!
//! Produces a JSON string describing all Sivgo web API endpoints following
//! the OpenAPI 3.0 specification.

/// Generate an OpenAPI 3.0 specification (as a JSON string) that documents
/// all the Sivgo web API endpoints.
pub fn generate_openapi_spec() -> String {
    let spec = serde_json::json!({
        "openapi": "3.0.3",
        "info": {
            "title": "Sivgo Web API",
            "description": "REST API for the Sivgo online SVG editor. Supports user authentication, document management, asset upload/download, user preferences sync, and plugin management.",
            "version": "0.1.0",
            "contact": {
                "name": "Sivgo Team"
            }
        },
        "servers": [
            {
                "url": "http://localhost:3000",
                "description": "Local development server"
            }
        ],
        "paths": {
            "/api/v1/agent/suggest": {
                "post": {
                    "summary": "Propose an SVG edit from a conversation",
                    "description": "Sends the SVG and chat to the configured AI provider. Returns a proposal without updating any stored document.",
                    "operationId": "suggestSvgEdit",
                    "security": [{ "bearerAuth": [] }],
                    "requestBody": {
                        "required": true,
                        "content": { "application/json": { "schema": {
                            "type": "object",
                            "required": ["svg", "prompt"],
                            "properties": {
                                "svg": { "type": "string", "maxLength": 262144 },
                                "prompt": { "type": "string", "maxLength": 4096 },
                                "selected_ids": { "type": "array", "maxItems": 100, "items": { "type": "string", "maxLength": 256 } },
                                "history": { "type": "array", "maxItems": 12, "items": {
                                    "type": "object",
                                    "required": ["role", "content"],
                                    "properties": {
                                        "role": { "type": "string", "enum": ["user", "assistant"] },
                                        "content": { "type": "string", "maxLength": 4096 }
                                    }
                                } }
                            }
                        } } }
                    },
                    "responses": {
                        "200": {
                            "description": "Suggestion, with SVG when an edit was proposed",
                            "content": { "application/json": { "schema": {
                                "type": "object",
                                "required": ["message", "svg"],
                                "properties": {
                                    "message": { "type": "string" },
                                    "svg": { "type": "string", "nullable": true },
                                    "operations": {
                                        "type": "array", "maxItems": 100,
                                        "description": "Optional object edits already resolved into svg. Apply svg once, or use operations to preserve native node identities; do not apply both.",
                                        "items": {
                                            "type": "object", "additionalProperties": false,
                                            "required": ["id", "attributes"],
                                            "properties": {
                                                "id": { "type": "string", "maxLength": 256 },
                                                "attributes": { "type": "object", "minProperties": 1, "maxProperties": 32,
                                                    "additionalProperties": { "type": "string", "nullable": true, "maxLength": 16384 } }
                                            }
                                        }
                                    }
                                }
                            } } }
                        },
                        "400": { "description": "Invalid input" },
                        "401": { "description": "Unauthorized" },
                        "429": { "description": "AI request limit reached" },
                        "502": { "description": "Provider error or rejected proposal" },
                        "503": { "description": "AI editing is disabled" },
                        "504": { "description": "Provider timed out" }
                    }
                }
            },
            "/api/v1/health": {
                "get": {
                    "summary": "Health check",
                    "operationId": "healthCheck",
                    "tags": ["system"],
                    "responses": {
                        "200": {
                            "description": "Server is healthy",
                            "content": {
                                "application/json": {
                                    "schema": {
                                        "type": "object",
                                        "properties": {
                                            "status": { "type": "string", "example": "ok" },
                                            "service": { "type": "string", "example": "sivgo-server" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            },
            "/api/v1/auth/register": {
                "post": {
                    "summary": "Register a new user",
                    "operationId": "register",
                    "tags": ["auth"],
                    "requestBody": {
                        "required": true,
                        "content": {
                            "application/json": {
                                "schema": { "$ref": "#/components/schemas/RegisterRequest" }
                            }
                        }
                    },
                    "responses": {
                        "201": {
                            "description": "User created",
                            "content": {
                                "application/json": {
                                    "schema": { "$ref": "#/components/schemas/AuthResponse" }
                                }
                            }
                        },
                        "400": { "description": "Invalid request body" },
                        "409": { "description": "Email already registered" }
                    }
                }
            },
            "/api/v1/auth/login": {
                "post": {
                    "summary": "Log in with email and password",
                    "operationId": "login",
                    "tags": ["auth"],
                    "requestBody": {
                        "required": true,
                        "content": {
                            "application/json": {
                                "schema": { "$ref": "#/components/schemas/LoginRequest" }
                            }
                        }
                    },
                    "responses": {
                        "200": {
                            "description": "Login successful",
                            "content": {
                                "application/json": {
                                    "schema": { "$ref": "#/components/schemas/AuthResponse" }
                                }
                            }
                        },
                        "401": { "description": "Invalid credentials" }
                    }
                }
            },
            "/api/v1/auth/oauth/{provider}": {
                "get": {
                    "summary": "Initiate OAuth2 login flow",
                    "operationId": "oauthLogin",
                    "tags": ["auth"],
                    "parameters": [
                        {
                            "name": "provider",
                            "in": "path",
                            "required": true,
                            "schema": { "type": "string", "enum": ["google", "github"] }
                        }
                    ],
                    "responses": {
                        "200": {
                            "description": "OAuth authorization URL",
                            "content": {
                                "application/json": {
                                    "schema": { "$ref": "#/components/schemas/OAuthLoginResponse" }
                                }
                            }
                        },
                        "400": { "description": "Unsupported provider" }
                    }
                }
            },
            "/api/v1/auth/oauth/callback": {
                "get": {
                    "summary": "OAuth2 callback endpoint",
                    "operationId": "oauthCallback",
                    "tags": ["auth"],
                    "parameters": [
                        {
                            "name": "code",
                            "in": "query",
                            "required": true,
                            "schema": { "type": "string" }
                        },
                        {
                            "name": "state",
                            "in": "query",
                            "required": true,
                            "schema": { "type": "string" }
                        }
                    ],
                    "responses": {
                        "200": {
                            "description": "OAuth login successful",
                            "content": {
                                "application/json": {
                                    "schema": { "$ref": "#/components/schemas/OAuthCallbackResponse" }
                                }
                            }
                        },
                        "400": { "description": "Invalid code or state" }
                    }
                }
            },
            "/api/v1/documents": {
                "get": {
                    "summary": "List documents owned by the authenticated user",
                    "operationId": "listDocuments",
                    "parameters":[{"$ref":"#/components/parameters/ListLimit"},{"$ref":"#/components/parameters/ListOffset"},{"$ref":"#/components/parameters/IncludeContent"}],
                    "tags": ["documents"],
                    "security": [{ "bearerAuth": [] }],
                    "responses": {
                        "200": {
                            "description": "Paged document metadata, ordered by creation time and id. SVG content is opt-in.",
                            "content": {
                                "application/json": {
                                    "schema": {
                                        "type": "array",
                                        "items": { "$ref": "#/components/schemas/Document" }
                                    }
                                }
                            }
                        },
                        "401": { "description": "Unauthorized" }
                    }
                },
                "post": {
                    "summary": "Create a new document",
                    "operationId": "createDocument",
                    "tags": ["documents"],
                    "security": [{ "bearerAuth": [] }],
                    "requestBody": {
                        "required": true,
                        "content": {
                            "application/json": {
                                "schema": { "$ref": "#/components/schemas/CreateDocumentRequest" }
                            }
                        }
                    },
                    "responses": {
                        "201": {
                            "description": "Document created",
                            "content": {
                                "application/json": {
                                    "schema": { "$ref": "#/components/schemas/Document" }
                                }
                            }
                        },
                        "400": { "description": "Invalid request" },
                        "401": { "description": "Unauthorized" }
                    }
                }
            },
            "/api/v1/documents/{id}": {
                "get": {
                    "summary": "Get a document by id",
                    "description": "Available to the owner and recipients of active direct View or Edit shares.",
                    "operationId": "getDocument",
                    "tags": ["documents"],
                    "security": [{ "bearerAuth": [] }],
                    "parameters": [
                        {
                            "name": "id",
                            "in": "path",
                            "required": true,
                            "schema": { "type": "string", "format": "uuid" }
                        }
                    ],
                    "responses": {
                        "200": {
                            "description": "Document found",
                            "content": {
                                "application/json": {
                                    "schema": { "$ref": "#/components/schemas/Document" }
                                }
                            }
                        },
                        "404": { "description": "Not found" }
                    }
                },
                "put": {
                    "summary": "Update a document",
                    "description": "The owner or an active direct Edit recipient must supply the revision from the most recent read or save.",
                    "operationId": "updateDocument",
                    "tags": ["documents"],
                    "security": [{ "bearerAuth": [] }],
                    "parameters": [
                        {
                            "name": "id",
                            "in": "path",
                            "required": true,
                            "schema": { "type": "string", "format": "uuid" }
                        }
                    ],
                    "requestBody": {
                        "required": true,
                        "content": {
                            "application/json": {
                                "schema": { "$ref": "#/components/schemas/UpdateDocumentRequest" }
                            }
                        }
                    },
                    "responses": {
                        "200": {
                            "description": "Document with its new revision",
                            "content": {
                                "application/json": { "schema": { "$ref": "#/components/schemas/Document" } }
                            }
                        },
                        "409": {"description":"Stale revision"},
                        "428": {"description":"Missing base_revision"},
                        "404": { "description": "Not found" }
                    }
                },
                "delete": {
                    "summary": "Delete a document",
                    "operationId": "deleteDocument",
                    "tags": ["documents"],
                    "security": [{ "bearerAuth": [] }],
                    "parameters": [
                        {
                            "name": "id",
                            "in": "path",
                            "required": true,
                            "schema": { "type": "string", "format": "uuid" }
                        }
                    ],
                    "responses": {
                        "204": { "description": "Document deleted" },
                        "404": { "description": "Not found" }
                    }
                }
            },
            "/api/v1/documents/{id}/versions": {
                "get": {
                    "summary": "List versions of a document",
                    "operationId": "listVersions",
                    "tags": ["documents"],
                    "security": [{ "bearerAuth": [] }],
                    "parameters": [
                        {"$ref":"#/components/parameters/ListLimit"},{"$ref":"#/components/parameters/ListOffset"},{"$ref":"#/components/parameters/IncludeContent"},
                        {
                            "name": "id",
                            "in": "path",
                            "required": true,
                            "schema": { "type": "string", "format": "uuid" }
                        }
                    ],
                    "responses": {
                        "200": {
                            "description": "Paged version metadata, oldest first. SVG content is opt-in.",
                            "content": {
                                "application/json": {
                                    "schema": {
                                        "type": "array",
                                        "items": { "$ref": "#/components/schemas/DocumentVersion" }
                                    }
                                }
                            }
                        }
                    }
                }
            },
            "/api/v1/documents/{id}/versions/{version}": {
                "get": {
                    "operationId":"getVersion","summary":"Get one complete SVG revision","tags":["documents"],"security":[{"bearerAuth":[]}],
                    "parameters":[{"name":"id","in":"path","required":true,"schema":{"type":"string","format":"uuid"}},
                                  {"name":"version","in":"path","required":true,"schema":{"type":"integer","format":"int64"}}],
                    "responses":{"200":{"description":"Full version","content":{"application/json":{"schema":{"$ref":"#/components/schemas/DocumentVersion"}}}},"404":{"description":"Not found"}}
                }
            },
            "/api/v1/documents/{id}/shares": {
                "get": {
                    "summary": "List document shares",
                    "operationId": "listDocumentShares",
                    "tags": ["shares"],
                    "security": [{ "bearerAuth": [] }],
                    "parameters": [
                        {
                            "name": "id",
                            "in": "path",
                            "required": true,
                            "schema": { "type": "string", "format": "uuid" }
                        }
                    ],
                    "responses": {
                        "200": {
                            "description": "List of shares",
                            "content": {
                                "application/json": {
                                    "schema": {
                                        "type": "array",
                                        "items": { "$ref": "#/components/schemas/DocumentShare" }
                                    }
                                }
                            }
                        },
                        "404": { "description": "Document not found" }
                    }
                },
                "post": {
                    "summary": "Create a document share",
                    "operationId": "createDocumentShare",
                    "tags": ["shares"],
                    "security": [{ "bearerAuth": [] }],
                    "parameters": [
                        {
                            "name": "id",
                            "in": "path",
                            "required": true,
                            "schema": { "type": "string", "format": "uuid" }
                        }
                    ],
                    "requestBody": {
                        "required": true,
                        "content": {
                            "application/json": {
                                "schema": { "$ref": "#/components/schemas/CreateShareRequest" }
                            }
                        }
                    },
                    "responses": {
                        "201": {
                            "description": "Share created",
                            "content": {
                                "application/json": {
                                    "schema": { "$ref": "#/components/schemas/DocumentShare" }
                                }
                            }
                        },
                        "400": { "description": "Invalid request" },
                        "404": { "description": "Document not found" }
                    }
                }
            },
            "/api/v1/documents/{id}/shares/{share_id}": {
                "delete": {
                    "summary": "Revoke a document share",
                    "operationId": "revokeDocumentShare",
                    "tags": ["shares"],
                    "security": [{ "bearerAuth": [] }],
                    "parameters": [
                        {
                            "name": "id",
                            "in": "path",
                            "required": true,
                            "schema": { "type": "string", "format": "uuid" }
                        },
                        {
                            "name": "share_id",
                            "in": "path",
                            "required": true,
                            "schema": { "type": "string", "format": "uuid" }
                        }
                    ],
                    "responses": {
                        "200": {
                            "description": "Share revoked",
                            "content": {
                                "application/json": {
                                    "schema": { "$ref": "#/components/schemas/DocumentShare" }
                                }
                            }
                        },
                        "404": { "description": "Document or share not found" }
                    }
                }
            },
            "/api/v1/shared/{token}": {
                "get": {
                    "summary": "Resolve a public or direct share token",
                    "operationId": "getSharedDocument",
                    "tags": ["shares"],
                    "parameters": [
                        {
                            "name": "token",
                            "in": "path",
                            "required": true,
                            "schema": { "type": "string" }
                        }
                    ],
                    "responses": {
                        "200": {
                            "description": "Shared document",
                            "content": {
                                "application/json": {
                                    "schema": { "$ref": "#/components/schemas/SharedDocumentResponse" }
                                }
                            }
                        },
                        "404": { "description": "Share not found, expired, or revoked" }
                    }
                }
            },
            "/api/v1/export": {
                "post": {
                    "summary": "Export SVG to PNG or normalized SVG",
                    "operationId": "exportDocument",
                    "tags": ["export"],
                    "requestBody": {
                        "required": true,
                        "content": {
                            "application/json": {
                                "schema": { "$ref": "#/components/schemas/ExportRequest" }
                            }
                        }
                    },
                    "responses": {
                        "200": {
                            "description": "Exported file",
                            "content": {
                                "image/png": {
                                    "schema": { "type": "string", "format": "binary" }
                                },
                                "image/svg+xml": {
                                    "schema": { "type": "string" }
                                }
                            }
                        },
                        "400": { "description": "Invalid SVG or parameters" }
                    }
                }
            },
            "/api/v1/assets": {
                "get": {
                    "summary": "List assets owned by the authenticated user",
                    "operationId": "listAssets",
                    "tags": ["assets"],
                    "security": [{ "bearerAuth": [] }],
                    "responses": {
                        "200": {
                            "description": "List of assets",
                            "content": {
                                "application/json": {
                                    "schema": {
                                        "type": "array",
                                        "items": { "$ref": "#/components/schemas/Asset" }
                                    }
                                }
                            }
                        }
                    }
                },
                "post": {
                    "summary": "Upload a new asset",
                    "operationId": "uploadAsset",
                    "tags": ["assets"],
                    "security": [{ "bearerAuth": [] }],
                    "requestBody": {
                        "required": true,
                        "content": {
                            "application/json": {
                                "schema": { "$ref": "#/components/schemas/UploadAssetRequest" }
                            }
                        }
                    },
                    "responses": {
                        "201": {
                            "description": "Asset uploaded",
                            "content": {
                                "application/json": {
                                    "schema": { "$ref": "#/components/schemas/Asset" }
                                }
                            }
                        },
                        "400": { "description": "Invalid request" }
                    }
                }
            },
            "/api/v1/assets/{id}": {
                "get": {
                    "summary": "Download an asset by id",
                    "operationId": "downloadAsset",
                    "tags": ["assets"],
                    "security": [{ "bearerAuth": [] }],
                    "parameters": [
                        {
                            "name": "id",
                            "in": "path",
                            "required": true,
                            "schema": { "type": "string", "format": "uuid" }
                        }
                    ],
                    "responses": {
                        "200": {
                            "description": "Asset data",
                            "content": {
                                "application/octet-stream": {
                                    "schema": { "type": "string", "format": "binary" }
                                }
                            }
                        },
                        "404": { "description": "Not found" }
                    }
                },
                "delete": {
                    "summary": "Delete an asset",
                    "operationId": "deleteAsset",
                    "tags": ["assets"],
                    "security": [{ "bearerAuth": [] }],
                    "parameters": [
                        {
                            "name": "id",
                            "in": "path",
                            "required": true,
                            "schema": { "type": "string", "format": "uuid" }
                        }
                    ],
                    "responses": {
                        "204": { "description": "Asset deleted" },
                        "404": { "description": "Not found" }
                    }
                }
            },
            "/api/v1/preferences": {
                "get": {
                    "summary": "Get user preferences",
                    "operationId": "getPreferences",
                    "tags": ["preferences"],
                    "security": [{ "bearerAuth": [] }],
                    "responses": {
                        "200": {
                            "description": "User preferences",
                            "content": {
                                "application/json": {
                                    "schema": { "$ref": "#/components/schemas/UserPreferences" }
                                }
                            }
                        }
                    }
                },
                "put": {
                    "summary": "Replace user preferences",
                    "operationId": "setPreferences",
                    "tags": ["preferences"],
                    "security": [{ "bearerAuth": [] }],
                    "requestBody": {
                        "required": true,
                        "content": {
                            "application/json": {
                                "schema": { "$ref": "#/components/schemas/UserPreferences" }
                            }
                        }
                    },
                    "responses": {
                        "200": { "description": "Preferences updated" }
                    }
                },
                "patch": {
                    "summary": "Partially update user preferences",
                    "operationId": "mergePreferences",
                    "tags": ["preferences"],
                    "security": [{ "bearerAuth": [] }],
                    "requestBody": {
                        "required": true,
                        "content": {
                            "application/json": {
                                "schema": {
                                    "type": "object",
                                    "description": "Partial UserPreferences object"
                                }
                            }
                        }
                    },
                    "responses": {
                        "200": { "description": "Preferences merged" }
                    }
                }
            },
            "/api/v1/plugins": {
                "get": {
                    "summary": "List all available plugins",
                    "operationId": "listPlugins",
                    "tags": ["plugins"],
                    "responses": {
                        "200": {
                            "description": "Plugin catalogue",
                            "content": {
                                "application/json": {
                                    "schema": {
                                        "type": "array",
                                        "items": { "$ref": "#/components/schemas/PluginInfo" }
                                    }
                                }
                            }
                        }
                    }
                }
            },
            "/api/v1/plugins/installed": {
                "get": {
                    "summary": "List plugins installed by the authenticated user",
                    "operationId": "listInstalledPlugins",
                    "tags": ["plugins"],
                    "security": [{ "bearerAuth": [] }],
                    "responses": {
                        "200": {
                            "description": "Installed plugins",
                            "content": {
                                "application/json": {
                                    "schema": {
                                        "type": "array",
                                        "items": { "$ref": "#/components/schemas/PluginInfo" }
                                    }
                                }
                            }
                        }
                    }
                }
            },
            "/api/v1/plugins/{pluginId}/install": {
                "post": {
                    "summary": "Install a plugin for the authenticated user",
                    "operationId": "installPlugin",
                    "tags": ["plugins"],
                    "security": [{ "bearerAuth": [] }],
                    "parameters": [
                        {
                            "name": "pluginId",
                            "in": "path",
                            "required": true,
                            "schema": { "type": "string" }
                        }
                    ],
                    "responses": {
                        "200": { "description": "Plugin installed" },
                        "404": { "description": "Plugin not found" },
                        "409": { "description": "Already installed" }
                    }
                }
            },
            "/api/v1/plugins/{pluginId}/uninstall": {
                "post": {
                    "summary": "Uninstall a plugin for the authenticated user",
                    "operationId": "uninstallPlugin",
                    "tags": ["plugins"],
                    "security": [{ "bearerAuth": [] }],
                    "parameters": [
                        {
                            "name": "pluginId",
                            "in": "path",
                            "required": true,
                            "schema": { "type": "string" }
                        }
                    ],
                    "responses": {
                        "200": { "description": "Plugin uninstalled" },
                        "404": { "description": "Plugin not installed" }
                    }
                }
            },
            "/api/v1/openapi.json": {
                "get": {
                    "summary": "Get OpenAPI specification",
                    "operationId": "getOpenApiSpec",
                    "tags": ["system"],
                    "responses": {
                        "200": {
                            "description": "OpenAPI 3.0 specification",
                            "content": {
                                "application/json": {
                                    "schema": { "type": "object" }
                                }
                            }
                        }
                    }
                }
            }
        },
        "components": {
            "parameters": {
                "ListLimit":{"name":"limit","in":"query","schema":{"type":"integer","minimum":1,"maximum":100,"default":50}},
                "ListOffset":{"name":"offset","in":"query","schema":{"type":"integer","minimum":0,"default":0}},
                "IncludeContent":{"name":"include_content","in":"query","description":"Include full SVG bodies for legacy clients.","schema":{"type":"boolean","default":false}}
            },
            "securitySchemes": {
                "bearerAuth": {
                    "type": "http",
                    "scheme": "bearer",
                    "bearerFormat": "JWT"
                }
            },
            "schemas": {
                "RegisterRequest": {
                    "type": "object",
                    "required": ["email", "username", "password"],
                    "properties": {
                        "email": { "type": "string", "format": "email" },
                        "username": { "type": "string" },
                        "password": { "type": "string", "format": "password" }
                    }
                },
                "LoginRequest": {
                    "type": "object",
                    "required": ["email", "password"],
                    "properties": {
                        "email": { "type": "string", "format": "email" },
                        "password": { "type": "string", "format": "password" }
                    }
                },
                "AuthResponse": {
                    "type": "object",
                    "required": ["token", "user"],
                    "properties": {
                        "token": { "type": "string" },
                        "user": { "$ref": "#/components/schemas/User" }
                    }
                },
                "OAuthLoginResponse": {
                    "type": "object",
                    "required": ["auth_url", "state"],
                    "properties": {
                        "auth_url": { "type": "string", "format": "uri" },
                        "state": { "type": "string" }
                    }
                },
                "OAuthCallbackResponse": {
                    "type": "object",
                    "required": ["access_token", "expires_in", "provider", "user"],
                    "properties": {
                        "access_token": { "type": "string" },
                        "refresh_token": { "type": "string", "nullable": true },
                        "expires_in": { "type": "integer" },
                        "provider": { "type": "string", "enum": ["google", "github"] },
                        "user": { "$ref": "#/components/schemas/OAuthUserInfo" }
                    }
                },
                "OAuthUserInfo": {
                    "type": "object",
                    "required": ["email", "name", "provider_user_id"],
                    "properties": {
                        "email": { "type": "string" },
                        "name": { "type": "string" },
                        "avatar_url": { "type": "string", "nullable": true },
                        "provider_user_id": { "type": "string" }
                    }
                },
                "User": {
                    "type": "object",
                    "properties": {
                        "id": { "type": "string", "format": "uuid" },
                        "email": { "type": "string" },
                        "username": { "type": "string" },
                        "created_at": { "type": "string", "format": "date-time" }
                    }
                },
                "Document": {
                    "type": "object",
                    "properties": {
                        "revision":{"type":"integer","format":"int64"},
                        "id": { "type": "string", "format": "uuid" },
                        "owner_id": { "type": "string", "format": "uuid" },
                        "title": { "type": "string" },
                        "svg_content": { "type": "string" },
                        "created_at": { "type": "string", "format": "date-time" },
                        "updated_at": { "type": "string", "format": "date-time" }
                    }
                },
                "DocumentVersion": {
                    "type": "object",
                    "properties": {
                        "id": { "type": "string", "format": "uuid" },
                        "document_id": { "type": "string", "format": "uuid" },
                        "version": { "type": "integer" },
                        "svg_content": { "type": "string" },
                        "created_at": { "type": "string", "format": "date-time" }
                    }
                },
                "CreateDocumentRequest": {
                    "type": "object",
                    "required": ["title"],
                    "properties": {
                        "title": { "type": "string" },
                        "svg_content": { "type": "string" }
                    }
                },
                "UpdateDocumentRequest": {
                    "type": "object",
                    "required":["base_revision"],
                    "properties": {
                        "base_revision":{"type":"integer","format":"int64","minimum":1},
                        "title": { "type": "string" },
                        "svg_content": { "type": "string" }
                    }
                },
                "SharePermission": {
                    "type": "string",
                    "enum": ["View", "Edit"]
                },
                "DocumentShare": {
                    "type": "object",
                    "required": ["id", "document_id", "created_by", "permission", "token", "created_at"],
                    "properties": {
                        "id": { "type": "string", "format": "uuid" },
                        "document_id": { "type": "string", "format": "uuid" },
                        "created_by": { "type": "string", "format": "uuid" },
                        "shared_with": { "type": "string", "format": "uuid", "nullable": true },
                        "permission": { "$ref": "#/components/schemas/SharePermission" },
                        "token": { "type": "string" },
                        "created_at": { "type": "string", "format": "date-time" },
                        "expires_at": { "type": "string", "format": "date-time", "nullable": true },
                        "revoked_at": { "type": "string", "format": "date-time", "nullable": true },
                        "last_accessed_at": { "type": "string", "format": "date-time", "nullable": true }
                    }
                },
                "CreateShareRequest": {
                    "type": "object",
                    "required": ["permission"],
                    "properties": {
                        "shared_with": { "type": "string", "format": "uuid", "nullable": true },
                        "permission": { "$ref": "#/components/schemas/SharePermission" },
                        "expires_at": { "type": "string", "format": "date-time", "nullable": true }
                    }
                },
                "SharedDocumentResponse": {
                    "type": "object",
                    "required": ["permission", "document"],
                    "properties": {
                        "permission": { "$ref": "#/components/schemas/SharePermission" },
                        "document": { "$ref": "#/components/schemas/Document" }
                    }
                },
                "ExportRequest": {
                    "type": "object",
                    "required": ["svg_content", "format"],
                    "properties": {
                        "svg_content": { "type": "string" },
                        "format": { "type": "string", "enum": ["Png", "Svg"] },
                        "width": { "type": "integer" },
                        "height": { "type": "integer" }
                    }
                },
                "Asset": {
                    "type": "object",
                    "required": ["id", "filename", "content_type", "size_bytes", "created_at", "url"],
                    "properties": {
                        "id": { "type": "string", "format": "uuid" },
                        "filename": { "type": "string" },
                        "content_type": { "type": "string" },
                        "size_bytes": { "type": "integer" },
                        "created_at": { "type": "string", "format": "date-time" },
                        "url": { "type": "string" }
                    }
                },
                "UploadAssetRequest": {
                    "type": "object",
                    "required": ["filename", "content_type", "data"],
                    "properties": {
                        "filename": { "type": "string" },
                        "content_type": { "type": "string" },
                        "data": { "type": "string", "format": "byte", "description": "Base64-encoded file data" }
                    }
                },
                "UserPreferences": {
                    "type": "object",
                    "properties": {
                        "theme": { "type": "string" },
                        "default_unit": { "type": "string" },
                        "grid_visible": { "type": "boolean" },
                        "guides_visible": { "type": "boolean" },
                        "snap_enabled": { "type": "boolean" },
                        "autosave_interval": { "type": "integer" },
                        "recent_colors": {
                            "type": "array",
                            "items": { "type": "string" }
                        },
                        "custom_shortcuts": {
                            "type": "array",
                            "items": {
                                "type": "array",
                                "items": { "type": "string" },
                                "minItems": 2,
                                "maxItems": 2
                            }
                        }
                    }
                },
                "PluginInfo": {
                    "type": "object",
                    "required": ["id", "name", "version", "description", "author"],
                    "properties": {
                        "id": { "type": "string" },
                        "name": { "type": "string" },
                        "version": { "type": "string" },
                        "description": { "type": "string" },
                        "author": { "type": "string" }
                    }
                }
            }
        }
    });

    serde_json::to_string_pretty(&spec).unwrap_or_else(|_| "{}".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_is_valid_json() {
        let spec = generate_openapi_spec();
        let parsed: serde_json::Value =
            serde_json::from_str(&spec).expect("spec should be valid JSON");
        assert_eq!(parsed["openapi"], "3.0.3");
    }

    #[test]
    fn spec_contains_all_endpoints() {
        let spec = generate_openapi_spec();
        let parsed: serde_json::Value = serde_json::from_str(&spec).unwrap();
        let paths = parsed["paths"].as_object().expect("paths should be object");

        let expected_paths = [
            "/api/v1/health",
            "/api/v1/auth/register",
            "/api/v1/auth/login",
            "/api/v1/documents",
            "/api/v1/documents/{id}",
            "/api/v1/documents/{id}/versions",
            "/api/v1/documents/{id}/versions/{version}",
            "/api/v1/documents/{id}/shares",
            "/api/v1/documents/{id}/shares/{share_id}",
            "/api/v1/shared/{token}",
            "/api/v1/export",
            "/api/v1/assets",
            "/api/v1/assets/{id}",
            "/api/v1/preferences",
            "/api/v1/plugins",
            "/api/v1/openapi.json",
        ];
        for path in &expected_paths {
            assert!(
                paths.contains_key(*path),
                "spec should contain path: {path}"
            );
        }
    }

    #[test]
    fn spec_has_security_scheme() {
        let spec = generate_openapi_spec();
        let parsed: serde_json::Value = serde_json::from_str(&spec).unwrap();
        let bearer = &parsed["components"]["securitySchemes"]["bearerAuth"];
        assert_eq!(bearer["type"], "http");
        assert_eq!(bearer["scheme"], "bearer");
    }
}
