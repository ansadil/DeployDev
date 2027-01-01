# User guide

DeployDev is a single-user desktop app. After launch, the sidebar opens Dashboard, Hosts, Projects, and Settings. Open documents appear as tabs in the workspace. Closing a tab or switching routes prompts when an editor still has unsaved changes.

If app lock is enabled, the lock screen appears first. Unlock with the app password before hosts and projects load.

## Dashboard

The dashboard summarizes the fleet:

- Online hosts versus configured hosts
- Project and service counts
- Host health
- Recently updated projects
- Recent deployments across projects

Use the dashboard to jump into a host or project, or to create a new project.

## Hosts

A host is a Docker endpoint DeployDev can reach.

**Local** runs `docker` on this computer. You can optionally set a Docker host override (`-H`).

**SSH** connects with a hostname, port (default 22), user, and either a password or a private key plus optional passphrase. Secrets are stored in the encrypted vault. Edit forms never prefill stored secrets; leave a secret field blank to keep the saved value.

Always **test** a new or changed host before relying on it. A successful test reports the Docker version. For SSH hosts it also captures the server fingerprint so later connections can reject a changed host key.

Deleting a host removes its saved connection, encrypted credentials, managed stacks, projects, env files, and deployment history. Containers already running on the host are left alone.

Open a host to use these tabs:

| Tab | What you can do |
| --- | --- |
| Overview | Live stats: containers, images, volumes, networks, stacks, disk, daemon info |
| Containers | Group containers by compose stack, run lifecycle actions, follow logs, inspect JSON, open an exec console, create stacks, run a new container |
| Images | List images grouped by id and tags; pull, import, export, retag, untag, remove, clone to another host |
| Volumes & networks | Create and remove volumes and networks |
| System | Disk usage charts, `docker info` fields, prune containers/images/volumes/networks/builder cache/all unused |

### Containers and stacks

The Containers tab lists stacks known to `docker compose ls` together with managed stack records stored by DeployDev.

- **Managed stacks** can be edited, deployed (`up`), stopped, restarted, pulled, or taken down.
- **Discovered stacks** were created outside DeployDev. You can stop them from the UI; their compose files are not rewritten unless you import them as a managed stack.

Standalone containers (no compose project label) appear in their own group. Actions include start, stop, restart, pause, unpause, kill, and remove. The exec console runs `docker exec <container> <shell> -c <command>` with `sh`, `bash`, `ash`, `dash`, or `zsh`.

### Images

Images that share an id are shown as one row with every tag. Cloning copies an image to another configured host through a temporary tar archive. If the destination already has the same image id or any of the source tags, the clone is skipped.

## Projects

A project is DeployDev’s deploy unit: a target host, a working directory, a compose file, env files, and history.

Create a project from **Projects** (search, edit, delete, and open from this list). A new project gets a starter compose file (`nginx:alpine` on port 8080) and an empty `.env` file. The compose project name is a slug derived from the display name.

If you leave the working directory blank, DeployDev uses:

```text
<baseDir>/projects/<slug>
```

`baseDir` defaults to `~/deploydev`.

Open a project for these tabs:

| Tab | What you can do |
| --- | --- |
| Deploy & services | Select env files, set deploy flags, deploy the project or one service, start/stop/restart/recreate/scale/remove/pull, follow service logs |
| Compose YAML | Edit YAML in CodeMirror; add or edit services with the form (comments in the file are preserved when possible) |
| Env files | Create, edit, mark default, delete; **Get from compose** fills variables referenced in the YAML |
| Files | Manage the working directory on the target host |
| History | Past deploy and compose actions with captured logs |
| Settings | Rename, change host or paths, delete the project |

### Deploy flow

1. Select the env files that should be passed as `--env-file`.
2. Optionally enable **build**, **pull always**, **force recreate**, or **remove orphans**.
3. Deploy. DeployDev writes the compose file and selected env files into the working directory, then runs `docker compose` in that directory.
4. Watch the streamed log. You can cancel an in-flight operation.

Until the first successful sync, live status may report that compose files are not on the host yet.

Compose actions recorded in history include deploy, pull, start, stop, restart, recreate, down (optionally with volumes), remove-service, and scale (1–100 replicas).

Saved compose YAML must parse and must define a non-empty top-level `services` mapping.

### Files

The Files tab is a jailed file manager for the project working directory.

- Lazy folder tree, grid or list, filter, hidden-file toggle
- Read-only text preview (first 200 KB). Binary files are detected and not shown as text
- New folder, rename, move, delete
- Upload files or folders from this PC, including OS drag-and-drop into the pane
- Download selected entries to a folder on this PC
- Drag entries within the working directory
- Drag entries out to the desktop (remote hosts stage a temporary local copy first)

Paths cannot leave the working directory. Names cannot contain `/`, `\`, `:`, or NUL. If the working directory does not exist yet, creating a folder or uploading files creates it. Deploying the project also writes compose and env files there.

## Settings

| Setting | Default | Notes |
| --- | --- | --- |
| Base directory | `~/deploydev` | Used when a project or stack omits a working directory |
| Poll interval | 5000 ms | Host availability and live stats; UI offers 2s–30s |
| Accent | cyan | Also violet, emerald, amber, rose |
| Log lines | 300 | Tail length when following logs; stored range 50–5000 |
| Confirm destructive | on | Extra confirm for deletes, prune, and similar actions |

**App lock** can be enabled with a password of 8–128 characters. When enabled, DeployDev starts locked. Use **Lock app** in the sidebar to lock the current session.

Local data lives in the Tauri app data directory for `com.deploydev.app` (on Windows, typically `%APPDATA%\com.deploydev.app`). See [Security](security.md).

## Unsaved changes

Compose, env, settings, and several forms register unsaved drafts. Leaving the route, switching a workspace tab, or closing the window asks you to stay or save and continue.
