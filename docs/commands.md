# Tauri command catalog

The Vue app calls these commands through `app/lib/api.ts`. Argument names below are the camelCase IPC fields. Streaming commands also take `opId` and an `onChunk` channel unless noted.

Registration lives in `src-tauri/src/lib.rs`.

## Operations

| Command | Purpose |
| --- | --- |
| `cancel_operation` | Cancel a streamed operation by `opId` |

## Hosts

| Command | Purpose |
| --- | --- |
| `test_host` | Probe SSH (if any) and Docker; return version and fingerprint |
| `list_hosts` | List hosts without secret values |
| `save_host` | Create or update a host and vault credentials |
| `delete_host` | Delete host, related projects/stacks/history, and vault entries |
| `get_host_summary` | Online flag, Docker version, or error |
| `host_stats` | Container/image/volume/network/stack counts, disk, `docker info` |

## Containers

| Command | Purpose |
| --- | --- |
| `list_containers` | `docker ps -a` JSON rows |
| `list_container_stats` | `docker stats --no-stream` JSON rows |
| `container_action` | `start`, `stop`, `restart`, `pause`, `unpause`, `kill`, `remove` |
| `inspect_container` | `docker inspect` object |
| `stream_container_logs` | Follow logs (`tail`, streamed) |
| `exec_container` | `docker exec` with allowed shell and streamed output |
| `run_container` | `docker run -d` from the run form |

## Images

| Command | Purpose |
| --- | --- |
| `list_images` | `docker images` JSON rows |
| `pull_image` | Pull with streamed progress |
| `image_action` | `remove` (optional force) or `inspect` |
| `import_image` | `docker load` from a local tar (SFTP upload on SSH hosts) |
| `export_image` | `docker save` to a local tar (SFTP download on SSH hosts) |
| `tag_image` | Add a tag |
| `retag_image` | Add a new tag, then remove the old one |
| `untag_image` | Remove one tag |
| `clone_image` | Copy an image to another host; skip if id or tag exists |

## System and storage

| Command | Purpose |
| --- | --- |
| `prune_system` | `containers`, `images`, `volumes`, `networks`, `builder`, or `all` |
| `list_volumes` / `create_volume` / `remove_volume` | Volume inventory and mutation |
| `list_networks` / `create_network` / `remove_network` | Network inventory and mutation |
| `read_host_file` | Read a text file at a host path (API wrapper exists; unused by current views) |

## Projects

| Command | Purpose |
| --- | --- |
| `list_projects` / `get_project` | Hydrated projects (env files, parsed services, last deployment) |
| `create_project` / `update_project` / `delete_project` | Project CRUD |
| `save_env_file` / `delete_env_file` | Env file CRUD |
| `deploy_project` | Sync files and `compose up -d` (optional single service) |
| `compose_action` | `deploy`, `deploy-service`, `pull`, `start`, `stop`, `restart`, `recreate`, `down`, `remove-service`, `scale` |
| `get_project_status` | `compose ps`; optional `sync` writes files first |
| `service_logs` | Follow logs for one service |
| `list_deployments` / `get_deployment_log` / `list_recent_deployments` | History |

Default list limits: project history 50 (max 200), recent dashboard activity 12 (max 50).

## Project files

All paths are relative to the project working directory.

| Command | Purpose |
| --- | --- |
| `list_project_files` | Lazy directory listing |
| `read_project_file` | Bounded text preview (200 KB) |
| `create_project_folder` | Create a folder (and the working directory if needed) |
| `rename_project_entry` | Rename a file or folder |
| `move_project_entries` | Move entries into a destination folder |
| `delete_project_entries` | Delete files or folders |
| `upload_project_paths` | Copy local files/folders into the working directory |
| `download_project_paths` | Copy working-directory entries to a local folder |
| `prepare_project_drag_out` | Local paths for native drag-out (stages remote files first) |

## Stacks

| Command | Purpose |
| --- | --- |
| `list_stacks` | Managed stacks merged with `docker compose ls` |
| `save_stack` / `delete_stack` | Managed stack records |
| `stack_action` | `up`, `down`, `restart`, `stop`, `pull` for a managed stack |
| `stop_discovered_stack` | Stop a compose project that DeployDev does not manage |

## Settings and app lock

| Command | Purpose |
| --- | --- |
| `get_settings` / `save_settings` | Base directory, poll interval, accent, log lines, confirm flag |
| `get_app_lock_state` | Whether lock is enabled and whether this session is locked |
| `enable_app_lock` / `change_app_lock_password` / `disable_app_lock` | Password management |
| `lock_app` / `unlock_app` | Session lock |

Settings validation: poll interval clamped to 1000–60000 ms, log lines to 50–5000, accent limited to the five named palettes.
