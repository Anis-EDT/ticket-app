# Ticket Management App — Project Guide for Claude

## What this is
Internal ticket management app built from a spec (`docs/spec.md`, French cahier des charges).
A company has teams; each team has one Team Admin and several Agents. Every agent can create
tickets addressed to the ADV or ADP departments. Agents can **read all tickets of their team** and
can **edit and soft-delete only their own**. The dashboard shows the same aggregated stats to everyone.

Read `docs/spec.md` and `docs/decisions.md` before any non-trivial change.

## Stack
- `backend/` — Rust (stable), Axum + Tokio, serde, `thiserror` for errors, `tracing` for logs
- `frontend/` — React 19 + TypeScript + Vite, React Router (`react-router` package), TanStack Query, Recharts, plain CSS (`src/index.css`)
- Storage, chosen at startup by `REPO` in `backend/.env`:
  - `memory` (default, used by tests): JSON fixtures in `backend/fixtures/`
  - `mongo`: MongoDB via the official `mongodb` crate (`backend/src/repo/mongo.rs`), `MONGODB_URI` + `MONGODB_DB`
  All data access goes through the traits in `repo/mod.rs`. Any new repo method must be implemented
  in BOTH `memory.rs` and `mongo.rs`.
- Mongo storage format: UUIDs as strings in `_id`, real BSON dates, enums as strings, plus
  `priority_rank` / `status_rank` on tickets for correct sorting. Keep `*Doc` structs in `mongo.rs`
  as the only place that knows this format.
- `cargo run --bin seed [-- --reset]` loads the fixtures into Mongo.

## Current phase
**Done: tickets read + write (POST/PATCH/DELETE), API + front, on fixtures or MongoDB.** No auth yet: the current
user is simulated with an `X-User-Id` request header (dev only) and a DEV user switcher in the front-end.
Next phases, in order: team management → real auth (see README).
Don't start a phase I haven't asked for.

Read `docs/architecture.md` for the layout, endpoints and permission matrix.

## About me (the developer)
I'm a senior TypeScript/React/Node dev. I'm **new to Rust** and using this project to learn it.
- In Rust code, explain non-obvious things (ownership/borrowing choices, lifetimes, `Arc`, traits,
  `?` and error conversion, async) in short comments or in your reply. Don't explain React or TS to me.
- Prefer idiomatic, simple Rust over clever Rust. No macros-heavy or generic-heavy abstractions
  unless they clearly pay off. Avoid `unwrap()`/`expect()` outside tests and startup.
- When there are several reasonable crates or patterns, name the options in one line each and pick one.

## Domain vocabulary
- UI text is in **French**. Code, identifiers, comments, commits: **English**.
- Ticket status: `Open` (Ouvert), `InProgress` (En cours), `Done` (Terminé)
- Priority: `Low` (Basse), `Normal` (Normale), `High` (Haute), `Critical` (Critique)
- Service: `ADV`, `ADP`
- App role: `TeamAdmin`, `Agent`. Business role (rôle métier) is a separate field (e.g. RH, Ingénieur d'affaires).
- Soft delete = `deleted_at` timestamp; soft-deleted records never appear in normal reads.

## Conventions
- API under `/api/v1`, JSON, snake_case fields, ISO-8601 UTC timestamps, UUID ids.
- Errors return `{ "error": { "code": "...", "message": "..." } }` with a proper HTTP status.
- List endpoints support `page`, `page_size`, `sort`, `order`, and filters; response is
  `{ "items": [...], "page", "page_size", "total" }`.
- Authorization is enforced **in the backend**, never only in the UI.
- Shared API types: keep `frontend/src/api/types.ts` in sync with the Rust DTOs.

## Commands
- Backend: `cd backend && cargo run` (port 3001) · tests `cargo test` · lint `cargo clippy --all-targets -- -D warnings` · fmt `cargo fmt`
- Seed Mongo: `cd backend && cargo run --bin seed -- --reset`
- Frontend (Node 22+): `cd frontend && npm run dev` (port 5173, proxies /api to 3001) · `npm run build` · `npm run lint` (oxlint)

## Working rules
- Before finishing any task: backend must pass `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`
  (and, when repo code changed, `TEST_REPO=mongo cargo test --tests` on a freshly seeded database);
  frontend must pass lint and build.
- Status lifecycle lives in `Status::can_transition_to` (models.rs); the API sends `allowed_statuses` per ticket so
  the front never re-implements it.
- Write tests (tests/writes.rs) create their own tickets and delete them at the end: never modify fixture tickets
  in a test, the read tests and the Mongo runs depend on them.
- Handlers use `AppJson` / `AppQuery` (src/extract.rs), not Axum's `Json` / `Query`, so bad input gets our JSON error.
- Every permission rule lives in `backend/src/permissions.rs` and gets a test (agent sees team tickets, cannot see other teams, etc.).
- Never commit `backend/.env` (credentials); `backend/.env.example` is the template.
- Small commits with clear messages. Don't commit unless I ask.
- If the spec is ambiguous, check `docs/decisions.md`; if it's not there, ask me instead of guessing.
