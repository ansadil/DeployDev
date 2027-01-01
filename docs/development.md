# Development

## Tooling

| Tool | Use |
| --- | --- |
| Bun | Install, Vite, Tauri CLI scripts |
| Vite 6 | Frontend dev server and production bundle |
| Vue 3 + TypeScript | UI |
| vue-tsc | `bun run typecheck` |
| Rust 2021 | Backend |
| Tauri 2 | Desktop shell, IPC, bundling |

Install dependencies from the repository root:

```bash
bun install
```

Cargo dependencies live in `src-tauri/Cargo.toml`. The first `tauri dev` or `tauri build` compiles the Rust crate (including bundled SQLite).

## Scripts

Defined in `package.json`:

```bash
bun run dev          # tauri dev (starts Vite via beforeDevCommand)
bun run dev:web      # Vite only at 127.0.0.1:1420
bun run typecheck    # vue-tsc --noEmit
bun run build:web    # frontend -> app/dist
bun run build        # tauri build
```

`tauri.conf.json` points `frontendDist` at `../app/dist` and `devUrl` at port 1420 with `strictPort`.

A plain browser can load the Vite UI, but Tauri `invoke` calls fail without the desktop runtime.

## Source layout

```text
app/
  App.vue                 Shell, sidebar, tabs, lock gate
  main.ts                 Vue bootstrap
  router/index.ts         Hash routes and unsaved-change guard
  views/                  Dashboard, hosts, projects, settings
  components/             Modals and host/project panels
  components/ui/          Modal, editor, log, icons, status
  stores/                 Pinia
  composables/            Operations, unsaved guard, file manager
  lib/                    api, types, compose, format
  assets/                 CSS and brand icon
src-tauri/
  tauri.conf.json         Window, CSP, bundle
  capabilities/           Default window permissions
  src/                    Rust backend
docs/                     This documentation
AGENTS.md                 JSDoc rules for app/ (and unused convex/ paths)
```

Generated or ignored: `node_modules/`, `app/dist/`, `src-tauri/target/`, `src-tauri/gen/`, `*.db`.

## Conventions

### Frontend

- Path alias `@/` maps to `app/`.
- Views and stores call `app/lib/api.ts`. Do not invoke Tauri commands from components.
- Types in `app/lib/types.ts` follow Rust `#[serde(rename_all = "camelCase")]`.
- Streaming helpers wrap callbacks in a Tauri `Channel`.
- Editors that can lose drafts should use `useUnsavedGuard`.

`AGENTS.md` requires JSDoc on `app/**/*.{ts,tsx,vue}`:

- `@file` header with `@module`, `@author`, `@since`, `@lastModified`, `@changelog`
- Function docs with `@param` / `@returns` / `@throws` as applicable
- Prepend a changelog line on every intentional edit

The same file currently mentions `convex/**`, which this repository does not contain.

### Backend

- New Tauri commands must be listed in `tauri::generate_handler!` in `src-tauri/src/lib.rs`.
- Add a matching wrapper in `app/lib/api.ts` and types in `app/lib/types.ts`.
- Docker work should go through `transport::exec` / `transport::docker` so local and SSH stay aligned.
- Escape remote shell arguments with the helpers in `transport.rs`. Do not concatenate untrusted strings into SSH commands.
- Project file paths must go through `normalize_relative_path` and stay under `workDir`.
- Keep secrets out of DTOs returned to the frontend.

Rust modules use comment headers similar to the frontend JSDoc style (module purpose, author, changelog).

## Adding a feature

1. Implement the command in the appropriate Rust module.
2. Register it in `lib.rs`.
3. Add the TypeScript DTO if needed.
4. Add the `api.ts` wrapper.
5. Wire the UI.
6. Run `bun run typecheck` and `bun run dev`.

For Docker behavior, exercise both a local host and an SSH host. File-manager changes should be tried on both as well, because local paths and SFTP take different transport branches.

## Packaging

`bun run build` produces platform bundles (`bundle.targets` is `all`). Icons live in `src-tauri/icons/`.

Windows notes:

- WebView2 runtime is required on the target machine.
- `keyring` is a Windows-only dependency.
- Release builds use `windows_subsystem = "windows"` so no console appears.

## Current gaps

These are documentation notes, not a roadmap commitment:

- No automated tests or CI workflow in the repository
- No root README existed before this documentation set
- `read_host_file` is exposed to the frontend API but is unused by current views
