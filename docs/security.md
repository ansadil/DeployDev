# Security

DeployDev is a local desktop tool. Anyone who can run code as your OS user can generally reach the same Docker engines and files the app can. The notes below describe what the app itself stores and checks.

## What stays on this computer

Tauri app data for identifier `com.deploydev.app`:

| Item | Protection |
| --- | --- |
| SSH passwords, private keys, passphrases | AES-256-GCM in `secrets.json` |
| Vault master key | Windows Credential Manager, or `master.key` as fallback |
| Host metadata, projects, compose YAML | SQLite `deploydev.db` |
| Env file contents and stack env content | SQLite, **plaintext** |
| Deployment logs | SQLite, **plaintext** (may include command output) |
| App lock password | Argon2id hash in the settings table |

The frontend receives host records with `hasPassword` / `hasKey` flags. Stored SSH secret values are not sent back to the UI.

The Settings screen states that secrets never reach the frontend. That applies to the SSH vault. Project env files are loaded into the UI because you edit them there, and they are stored in SQLite as written.

## SSH

- First successful connection can record the host key fingerprint (trust on first use).
- Later connections reject a fingerprint mismatch. Recover by removing and re-adding the host after you confirm the server key change is legitimate.
- Remote Docker arguments are POSIX-escaped before they are sent over SSH.
- Sessions are pooled and dropped when a host is saved or deleted so new credentials take effect.

The SSH user on a remote host needs permission to run Docker. Treat that account as equivalent to Docker admin on that machine.

## Docker

DeployDev runs the Docker CLI. It does not sandbox containers. Compose files, bind mounts, privileged flags, and exec commands have the same power they would have if you typed them yourself.

Container exec is limited to shells `sh`, `bash`, `ash`, `dash`, and `zsh`, then runs the command with `-c`. The command string is still executed inside the container.

## App lock

App lock is a session gate for the desktop UI:

- Password length 8–128 characters
- Hash stored with Argon2
- Process starts locked when a hash exists
- Unlock verifies the password and clears the in-memory lock flag
- Locking clears cached hosts, projects, and activity from the Pinia store

Backend commands that list hosts, deploy, exec, or read files do **not** currently check the lock flag. The lock screen is the control that keeps the workspace hidden. Unlock attempts are not rate-limited in the backend.

App lock does not encrypt `deploydev.db`.

## Project file manager

Working-directory operations reject `..` and reserved characters in relative paths and names. That jail is path-string based. Listing and reads follow symbolic links, so a symlink inside the working directory can point at another location the Docker/SSH user can read.

Upload reads the local paths the UI supplies (file dialog or OS drop). Download writes to the local folder the UI supplies.

## Local files and dialogs

Image import/export uses paths chosen in the native dialog. The backend commands accept the path string they are given.

`read_host_file` can read a text file at an arbitrary path on a configured host. Current views do not call it.

## Network

The UI CSP allows only self, data/blob images, inline styles, and Tauri IPC. DeployDev does not phone home. Outbound network use is whatever Docker, image pulls, and SSH already do for the hosts you configure.

## Practical handling

- Keep the OS account that runs DeployDev as trusted as the Docker hosts it manages.
- Prefer SSH keys over passwords.
- Treat project env files and deployment logs as secret-bearing.
- Back up the app data directory if you need to move the workspace; include the vault and, on fallback installs, `master.key`. Losing the master key makes stored SSH secrets unreadable.
- After a legitimate SSH host key rotation, delete and recreate the host so a new fingerprint can be pinned.
