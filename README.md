# DeployDev

DeployDev is a desktop workspace for deploying and managing Docker on this computer and on remote hosts over SSH. It combines host operations (containers, images, volumes, networks) with compose projects, env files, deployment history, and a working-directory file manager.

The app is a local Tauri 2 window. There is no DeployDev server, account, or cloud control plane. Hosts, projects, logs, and settings stay on this machine.

## Features

- **Hosts** — Local Docker CLI or SSH, with password or private-key auth and pinned SSH host keys
- **Containers** — Lifecycle actions, live stats, logs, inspect, exec console, and `docker run`
- **Images** — Pull, import/export archives, tag management, and clone between hosts
- **Storage and system** — Volumes, networks, disk usage, daemon info, and prune tools
- **Projects** — Compose YAML, env files, deploy flags, per-service actions, live status, and history
- **Stacks** — Managed compose stacks plus stacks discovered on a host
- **Files** — Browse, upload, download, rename, move, delete, and drag project working-directory files
- **App lock** — Optional password gate for the desktop session

## Requirements

- [Bun](https://bun.sh/) for the frontend toolchain
- [Rust](https://www.rust-lang.org/) (stable) and the [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS
- Docker Engine or Docker Desktop, with `docker` and `docker compose` on `PATH`
- For remote hosts: SSH access, a Docker daemon the SSH user can control, and SFTP

On Windows, Tauri uses Microsoft Edge WebView2. The vault master key is stored in Windows Credential Manager when that store is available.

## Quick start

```bash
bun install
bun run dev
```

`bun run dev` starts the Vite frontend on `http://127.0.0.1:1420` and opens the Tauri window.

| Script | Purpose |
| --- | --- |
| `bun run dev` | Desktop development (`tauri dev`) |
| `bun run dev:web` | Frontend only (Vite). Tauri commands are unavailable in a plain browser |
| `bun run typecheck` | Vue / TypeScript check |
| `bun run build` | Production desktop bundle (`tauri build`) |
| `bun run build:web` | Frontend production build into `app/dist` |

## First run

1. Open **Hosts** and add a local engine or an SSH host.
2. Test the connection so DeployDev can confirm Docker and pin the SSH fingerprint.
3. Open **Projects**, create a project, and point it at that host.
4. Edit compose YAML and env files, then deploy. Files are written under the project working directory on the target host.

Default managed paths:

- Projects: `~/deploydev/projects/<slug>`
- Stacks: `~/deploydev/stacks/<project-name>`

Change the base directory in **Settings**.

## Documentation

| Document | Contents |
| --- | --- |
| [docs/README.md](docs/README.md) | Documentation index |
| [docs/user-guide.md](docs/user-guide.md) | Screens, workflows, and settings |
| [docs/architecture.md](docs/architecture.md) | Process layout, data model, deploy pipeline |
| [docs/development.md](docs/development.md) | Repo layout, conventions, and build notes |
| [docs/security.md](docs/security.md) | Local data, credentials, SSH, and current boundaries |
| [docs/commands.md](docs/commands.md) | Tauri command catalog used by the frontend |

## Repository layout

```text
app/                 Vue 3 frontend (Vite root)
src-tauri/           Tauri / Rust backend
src-tauri/src/       Commands, SQLite, SSH transport, secret vault
docs/                Project documentation
```

## License

No license file is included in this repository.
