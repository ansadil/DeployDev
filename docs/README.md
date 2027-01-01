# DeployDev documentation

Start with the repository [README](../README.md) for install and first run. The pages below go deeper.

| Document | Audience | What it covers |
| --- | --- | --- |
| [User guide](user-guide.md) | Operators | Dashboard, hosts, projects, stacks, files, settings |
| [Architecture](architecture.md) | Developers | Frontend, Tauri commands, SQLite, Docker/SSH transport |
| [Development](development.md) | Contributors | Tooling, layout, JSDoc rules, adding commands |
| [Security](security.md) | Operators and developers | Secrets, local data, SSH pinning, app lock, file jail |
| [Command catalog](commands.md) | Developers | Every backend command registered with Tauri |

In-source comments are the detailed API notes:

- Vue / TypeScript: JSDoc `@file` headers, function docs, and changelogs under `app/`
- Rust: module and function comments under `src-tauri/src/`
