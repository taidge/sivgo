# Sivgo

Sivgo is a Rust SVG vector graphics editor prototype inspired by Inkscape. The current workspace provides a native Glory/Apace desktop application with Sapid widgets and a Salvo REST API backend; a Web/WASM client is not present in this worktree.

## Architecture

Sivgo is organized as a Cargo workspace with 15 crates:

| Crate | Description |
|-------|-------------|
| `sivgo-math` | 2D geometry primitives, transforms, bezier curves, hit testing |
| `sivgo-dom` | SVG document model with arena-based tree and all SVG elements |
| `sivgo-style` | CSS cascade, specificity, computed values, inheritance and stylesheet rules for rendering |
| `sivgo-render` | `RenderBackend` trait and the tiny-skia CPU backend |
| `sivgo-path-ops` | Boolean path operations (union, intersect, diff, xor), offset, simplify |
| `sivgo-text` | Text shaping via cosmic-text, SVG text layout, text-to-path |
| `sivgo-filters` | All SVG filter primitives (blur, blend, lighting, etc.) |
| `sivgo-trace` | Bitmap-to-vector tracing (potrace algorithm) |
| `sivgo-io` | Export: SVG, SVGZ, PNG, JPEG, WebP, PDF, EPS, DXF. Import: SVG, SVGZ, bitmaps, and a partial PDF reader |
| `sivgo-core` | Editor engine: tools, commands, undo/redo, snapping, selection |
| `sivgo-plugin` | Plugin manifests and a permission model. Modules are validated with `wasmparser` and run on a small built-in interpreter that covers numeric functions only; the scripting layer is a restricted expression DSL, not a Lua runtime |
| `sivgo-ui` | Glory semantic UI components and Sapid controls used by the desktop app |
| `sivgo-agent` | OpenAI-compatible conversation client and SVG proposal validation |
| `sivgo-desktop` | Desktop application binary (Glory Apace desktop host) |
| `sivgo-web` | Salvo REST API backend for documents, assets, export, preferences, plugins, and AI suggestions |

Each crate depends only on what it actually uses:

```
sivgo-math    (foundation, no internal dependencies)
sivgo-dom     math
sivgo-style   dom
sivgo-path-ops
sivgo-text    math
sivgo-filters
sivgo-trace   math
sivgo-render  math + dom + style + text + filters
sivgo-io      math + dom + render + trace
sivgo-core    math + dom + style + path-ops + text
sivgo-plugin  math + dom
sivgo-agent   dom
sivgo-ui      math + core + dom + render
sivgo-desktop math + dom + style + render + io + core + plugin + ui + agent
sivgo-web     dom + render + agent
```

## Prerequisites

- **Rust** 1.99+ (install via [rustup](https://rustup.rs))
- **just** command runner (install via `cargo install just`)

The native UI uses Glory, Sapid and Kartis 0.10.0, with Apace 0.4.0 and Wingy 0.31.2. The workspace manifest and lockfile specify the tested versions. Use `cargo test --workspace --locked`
to verify the checked-in dependency set. Cargo inherits the caller's build
environment. Run `cargo metadata --no-deps --format-version 1` in this workspace
to find its effective `target_directory`. The previous Dioxus app is preserved
on `old-dioxus`.

The standalone server stores accounts, linked sign-ins, documents, revision history, shares, assets, and preferences in SQLite. The default database is `sivgo.sqlite3` in the working directory. Set `SIVGO_DATABASE_PATH` to a file on persistent local storage, or use `:memory:` for a disposable session. Multiple processes on the same host can share the file. For a live backup, use SQLite’s online backup command (`.backup`) and restore the backup before starting the server.

See the [Inkscape comparison and development history](docs/inkscape-parity.md)
for current feature gaps and the order of work.

## Quick Start

```sh
# Build everything
just build

# Run all tests
just test

# Run the desktop app
just desktop

# Run the web server
just serve

# Render an SVG to PNG from CLI
just render examples/basic_shapes.svg output.png
```

For local development, `sivgo-web` uses permissive CORS defaults. Production runs must set a non-default `JWT_SECRET`, set
`SIVGO_ENV=production`, and provide exact frontend origins through
`CORS_ALLOWED_ORIGINS`, for example:

```sh
SIVGO_ENV=production \
JWT_SECRET=<strong-random-secret-at-least-32-bytes> \
CORS_ALLOWED_ORIGINS=https://app.example.com \
just serve
```

When the server is reachable only through a trusted reverse proxy that
sanitizes client-IP headers, set `TRUST_PROXY_HEADERS=true`. Leave it unset for
direct deployments so forged `X-Forwarded-For` values cannot bypass rate
limiting.

## Document API

Creating or reading a document returns its integer `revision`. Include that number as `base_revision` on each PUT, including title changes. A successful save returns the next revision. On HTTP 409, fetch the latest drawing and reconcile the edits before retrying. HTTP 428 signals a missing base revision.

Document and version lists return metadata in pages of 50 by default. Use `limit` (1–100) and `offset` to paginate. Existing clients that need complete list items can use `include_content=true`. Owners can fetch a single snapshot at `GET /api/v1/documents/{id}/versions/{version}`. Public share links are view-only. Authenticated recipients of a direct share can read the current revision through their link or the document GET endpoint. Recipients with Edit permission can save using the document PUT endpoint. Revocation and expiry apply to subsequent reads and saves.

## Desktop file recovery

**File → Open Recent** lists drawings opened or saved in the editor and lets
you clear the list. A missing file is removed when you try to open it.
The recent file limit and autosave interval are under **Preferences → I/O**.

Autosave writes a separate recovery draft for unsaved changes. On the next
launch after an interruption, Sivgo offers the latest available draft.
**File → Recover Draft** opens the same prompt if you chose **Later**.
A recovered drawing is unsaved and asks for a destination when you save.
Saving a drawing or explicitly discarding its edits removes its recovery
draft. Recovery files are limited to 128 MiB each. SVG and SVGZ saves stage a
complete replacement beside the destination before publishing it.

## AI Agent

Open **AI Agent** from the desktop toolbar. In provider settings, enter the API
base URL (including its version prefix, such as `https://api.openai.com/v1`),
a model ID supported by that provider, and its API key if required. A local
provider can use HTTP on a loopback address. The desktop keeps settings and
chat in memory. Set `SIVGO_AI_BASE_URL`, `SIVGO_AI_MODEL`, and
`SIVGO_AI_API_KEY` before launch to prefill the fields.

Send an instruction such as “Add a blue circle in the center.” The provider
receives the current SVG and recent chat. Review the proposed drawing in the
sidebar, then choose **Apply edit** or **Discard**. Applying records one undo
step. You can ask a follow-up or start a new chat. Suggestions apply to the
drawing state used for the request. AI editing accepts SVG source up to 256 KiB
and proposals within the supported static SVG subset.

Attribute-only proposals can target objects by XML ID. The review lists each
attribute's old and new values. This path retains internal node IDs, selection,
layers, and unrelated objects. Structural or text changes use a clearly labeled
full drawing replacement. **Stop AI request** cancels the provider connection
and restores the instruction for retrying. See the
[agent protocol and workflow](docs/ai-agent.md) for examples and limits.

The same provider integration is available at authenticated
`POST /api/v1/agent/suggest`. Set `SIVGO_AI_ENABLE_API=1` and the provider
environment variables on the server to enable it. Send JSON with `svg`,
`prompt`, optional `history` (entries with `role` and `content`), and optional
`selected_ids` (SVG XML IDs). The response contains `message` and nullable
`svg`. Clients decide how to apply the suggestion. The endpoint shares a
per-process limit of 10 requests per minute and two concurrent provider calls.
Object-edit responses also contain optional `operations`, already resolved into
`svg`. Apply the SVG once, or use operations to retain native object identities;
do not apply both representations.
See `/api/v1/openapi.json` for the schema and the
[OpenAI Chat Completions reference](https://developers.openai.com/api/reference/resources/chat/subresources/completions/methods/create)
for the upstream protocol.

## Project Layout

```
sivgo/
  Cargo.toml              # Workspace root
  justfile                 # Task runner recipes
  crates/                  # All 15 library and binary crates
  docs/                    # Architecture docs
  examples/                # Sample SVG files
  tests/visual/            # SVG corpus for deterministic renders and reference-pixel tests
  crates/dom/benches/      # DOM parsing and serialization benchmarks
  crates/render/benches/   # Reference-heavy frame rendering benchmark
  fuzz/                    # Fuzz testing targets
  .github/workflows/       # CI pipeline
```

## License

Licensed under the Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE)).
