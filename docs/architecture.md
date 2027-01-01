# Architecture

DeployDev is a Tauri 2 desktop application. The Vue 3 UI talks only to local Tauri commands. The Rust process owns SQLite, the secret vault, SSH sessions, and Docker CLI execution.

```text
┌─────────────────────────────────────────────────────────┐
│  Tauri window                                           │
│  Vue 3 + Pinia + Vue Router (hash)                      │
│  app/lib/api.ts  ── invoke / Channel ──┐                │
└────────────────────────────────────────┼────────────────┘
                                         ▼
┌─────────────────────────────────────────────────────────┐
│  src-tauri                                              │
│  commands → AppState (SQLite, vault, ops, lock flag)    │
│                    │                                    │
│                    ▼                                    │
│              transport.rs                               │
│         local `docker` process  or  pooled SSH + SFTP   │
└─────────────────────────────────────────────────────────┘
```

There is no HTTP API for DeployDev itself. Docker is driven through the CLI so local and remote hosts share one command model.

## Frontend

Vite root is `app/`. Entry is `app/main.ts`.

| Area | Role |
| --- | --- |
| `app/router/index.ts` | Hash routes: `/`, `/hosts`, `/hosts/:id`, `/projects`, `/projects/:id`, `/settings` |
| `app/stores/app.ts` | Hosts, projects, settings, lock state, availability summaries |
| `app/stores/workspace.ts` | MDI document tabs |
| `app/stores/ui.ts` | Toasts and confirm dialog |
| `app/stores/guards.ts` | Unsaved-change registry |
| `app/lib/api.ts` | Typed wrappers around every Tauri command and stream channel |
| `app/lib/types.ts` | DTOs matching Rust `camelCase` models |
| `app/lib/compose.ts` | Compose parse, service form mapping, env-variable extraction |
| `app/composables/useOperation.ts` | Streamed operations and the log modal |
| `app/composables/useProjectFileManager.ts` | File manager selection, mutations, drag and drop |

The shell (`app/App.vue`) applies settings, gates on app lock, loads workspace data after unlock, polls host availability, and intercepts window close when drafts are dirty.

UI assets are local: Inter Variable, JetBrains Mono Variable, Material Design Icons paths, Tailwind CSS v4. Content Security Policy in `tauri.conf.json` does not allow remote script or font loads.

## Backend modules

| Module | Responsibility |
| --- | --- |
| `lib.rs` | Tauri setup, `AppState`, command registration, drag and dialog plugins |
| `docker.rs` | Host CRUD and Docker resource commands |
| `deploy.rs` | Projects, env files, compose operations, stacks, settings |
| `project_files.rs` | Working-directory list, preview, and jailed mutations |
| `transport.rs` | Local process exec, SSH pool, SFTP, recursive file copy |
| `db.rs` | Schema, row mapping, compose validation |
| `secrets.rs` | AES-256-GCM vault for SSH credentials |
| `app_lock.rs` | Argon2 password hash and session lock flag |
| `models.rs` | Serializable DTOs |
| `error.rs` | Single serializable error type returned to the UI |

Startup:

1. Resolve the app data directory and create it if needed.
2. Open `deploydev.db` and apply `CREATE TABLE IF NOT EXISTS`.
3. If an app-lock hash exists, start with `locked = true`.
4. Open the secret vault (`secrets.json` plus master key).

## Persistence

SQLite tables:

| Table | Contents |
| --- | --- |
| `hosts` | Connection metadata and pinned SSH fingerprint (no secrets) |
| `projects` | Name, slug, host, working directory, compose YAML, selected env ids |
| `env_files` | Per-project env file name and content |
| `deployments` | Action, status, compose snapshot, captured log, timings |
| `stacks` | Managed stack compose YAML and env content |
| `settings` | JSON app settings (`app`) and app-lock hash (`app_lock`) |

Foreign keys are enforced in application SQL, not in the schema. `delete_host` removes that host’s projects, env files, deployments, stacks, and vault entries.

All database access goes through one `Mutex<Connection>`.

Application data files:

| File | Role |
| --- | --- |
| `deploydev.db` | Workspace database |
| `secrets.json` | Encrypted SSH secrets keyed by `{hostId}:password`, `{hostId}:private_key`, `{hostId}:passphrase` |
| `master.key` | Fallback 32-byte master key when the OS keyring is unavailable |
| `drag-out/` | Temporary staging for dragging remote project files onto this PC |

On Windows the master key is stored in Credential Manager under service `com.deploydev.app`. Other platforms currently use the fallback key file.

## Host runtime and transport

`runtime_for` loads host metadata from SQLite and decrypts credentials into a `HostRuntime` that never serializes to the frontend.

**Local:** `tokio::process` runs `docker` with argv. Optional `-H` is prepended. Working directories use the process `current_dir`. On Windows the child is started without a console window.

**SSH:** `russh` opens a pooled session (TCP 20s, handshake 30s, auth 30s, keepalive, idle expiry 5 minutes, up to 8 channels). Commands are built as `cd <dir> && docker <escaped args>`. Paths that start with `~/` expand through `$HOME`. File transfer uses SFTP.

SSH host keys are hashed as `SHA256:<hex>` of the OpenSSH public key encoding. If a fingerprint is stored and the server presents a different key, the handshake fails.

Streaming commands take a frontend `opId` and a Tauri `Channel`. `cancel_operation` trips the matching `CancellationToken`. Local children are killed; SSH channels stop reading.

## Deploy pipeline

For a project operation DeployDev:

1. Loads the project, host runtime, and selected env files.
2. Inserts a `deployments` row with status `running` and a compose YAML snapshot.
3. Writes the compose file and each selected env file into `workDir` (local filesystem or SFTP).
4. Runs `docker compose -p <slug> -f <composeFilename> [--env-file ...] <action>` in `workDir`.
5. Streams stdout/stderr, caps the stored log at 400,000 characters, and finalizes status (`success`, `failed`, or `cancelled`).

Managed stacks follow the same write-then-compose pattern, with optional `.env` content.

Compose YAML is validated on save: it must be YAML, and `services` must be a non-empty mapping.

## File manager jail

Every project-file command resolves the project’s `workDir`, then normalizes the relative path:

- Empty and `.` segments are ignored; `..` is rejected
- `\`, `:`, and NUL are rejected
- Entry names cannot contain path separators

Uploads copy from absolute paths on this PC into that directory. Downloads copy the other way. Drag-out on a local host returns real paths; on SSH it downloads into `drag-out/<projectId>/<uuid>/` first.

## Command surface

The frontend never calls `invoke` outside `app/lib/api.ts`. The registered command list is in [commands.md](commands.md) and `src-tauri/src/lib.rs`.
