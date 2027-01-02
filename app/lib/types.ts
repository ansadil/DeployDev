/**
 * @file Shared TypeScript types mirroring the Rust backend DTOs.
 *
 * Keeps the Vue layer strongly typed for hosts, projects, env files, compose
 * services, deployments, stacks, settings and streamed log chunks.
 *
 * @module lib/types
 * @author Eng.Adel
 * @since 2026-12-30
 * @lastModified 2027-01-02T11:50:00+03:00
 *
 * @changelog
 *   - 2027-01-02T11:50:00+03:00 | by AI Agent | Added container network attachment and network member types for connect/disconnect management
 *   - 2027-01-01T15:05:00Z | by AI Agent | Merged file-manager drag-out types with language settings types after combining the two local copies
 *   - 2027-01-01T13:58:00Z | by AI Agent | Added drag-out preview icon path to the project file drag-out payload
 *   - 2027-01-01T13:55:00Z | by AI Agent | Added project file manager mutation and drag-out interfaces
 *   - 2027-01-01T11:15:00Z | by AI Agent | Added the AppLanguage union and language field to AppSettings for English and Arabic locales
 *   - 2027-01-01T10:21:19Z | by AI Agent | Added the AppTheme union and theme field to AppSettings for dark and light modes
 *   - 2026-12-31T06:58:20Z | by AI Agent | Added project file browser listing, entry and preview interfaces for host working directory browsing
 *   - 2026-12-31T02:00:47Z | by AI Agent | Renamed app and project from DeplyDev to DeployDev
 *   - 2026-12-31T01:03:26Z | by Eng.Adel Agent | Added AppLockState interface for app lock status and unlock gating
 *   - 2026-12-31T00:47:25Z | by Eng.Adel Agent | Added CloneImageResult interface for host-to-host image clone responses
 *   - 2026-12-31T00:38:15Z | by Eng.Adel Agent | Added grouped DockerImage interface carrying all tags, digest and size for the images panel
 *   - 2026-12-30T21:23:56Z | by Eng.Adel Agent | Added ExecOutcome interface for container exec results
 *   - 2026-12-30T10:00:00Z | by Eng.Adel Agent | Added frontend DTO interfaces matching backend models
 */

/** Connection kind for a Docker host. */
export type HostKind = 'local' | 'ssh'

/** SSH authentication method. */
export type AuthType = 'password' | 'key'

/** Docker host record returned by the backend (without secrets). */
export interface Host {
  /** Unique host id. */
  id: string
  /** Display name. */
  name: string
  /** Connection kind. */
  kind: HostKind
  /** Optional local Docker endpoint override. */
  dockerHost?: string | null
  /** SSH hostname when kind is `ssh`. */
  sshHost?: string | null
  /** SSH port when kind is `ssh`. */
  sshPort?: number | null
  /** SSH login user. */
  sshUser?: string | null
  /** SSH auth method. */
  authType?: AuthType | null
  /** Trusted SSH host key fingerprint. */
  hostFingerprint?: string | null
  /** Whether a password is stored for the host. */
  hasPassword: boolean
  /** Whether a private key is stored for the host. */
  hasKey: boolean
  /** Creation timestamp. */
  createdAt: string
  /** Last update timestamp. */
  updatedAt: string
}

/** Form payload for creating or editing a host. */
export interface HostInput {
  /** Existing host id when editing. */
  id?: string
  /** Display name. */
  name: string
  /** Connection kind. */
  kind: HostKind
  /** Optional local Docker endpoint override. */
  dockerHost?: string
  /** SSH hostname. */
  sshHost?: string
  /** SSH port. */
  sshPort?: number
  /** SSH user. */
  sshUser?: string
  /** SSH auth method. */
  authType?: AuthType
  /** SSH password, sent only when changed. */
  password?: string
  /** OpenSSH private key contents, sent only when changed. */
  privateKey?: string
  /** Private key passphrase. */
  passphrase?: string
  /** Trusted fingerprint learned from a successful test. */
  hostFingerprint?: string
}

/** Result of testing a host connection. */
export interface TestResult {
  /** Whether Docker responded. */
  ok: boolean
  /** Human readable status or error. */
  message: string
  /** Docker server version when reachable. */
  version?: string | null
  /** SSH host key fingerprint when applicable. */
  fingerprint?: string | null
}

/** Cached host availability summary. */
export interface HostSummary {
  /** Whether the daemon answered. */
  online: boolean
  /** Docker server version. */
  version?: string | null
  /** Error text when offline. */
  error?: string | null
}

/** Disk usage row from `docker system df`. */
export interface DiskRow {
  /** Resource type. */
  Type?: string
  /** Total count. */
  TotalCount?: string
  /** Active count. */
  Active?: string
  /** Human readable size. */
  Size?: string
  /** Reclaimable space. */
  Reclaimable?: string
  [key: string]: unknown
}

/** Aggregated Docker statistics for a host. */
export interface HostStats {
  /** Total containers. */
  containersTotal: number
  /** Running containers. */
  running: number
  /** Paused containers. */
  paused: number
  /** Stopped containers. */
  stopped: number
  /** Local images. */
  images: number
  /** Volumes. */
  volumes: number
  /** Networks. */
  networks: number
  /** Compose stacks. */
  stacks: number
  /** Disk usage rows. */
  disk: DiskRow[]
  /** Raw `docker info` object. */
  info: Record<string, unknown>
}

/** Streamed log/progress chunk. */
export interface LogChunk {
  /** Stream label: `stdout`, `stderr`, `system` or `done`. */
  stream: string
  /** Chunk payload. */
  data: string
}

/** Result of executing a one-shot command inside a container. */
export interface ExecOutcome {
  /** Process exit code (`-1` when unavailable or cancelled). */
  exitCode: number
  /** Captured standard output. */
  stdout: string
  /** Captured standard error. */
  stderr: string
  /** True when the operation was cancelled by the user. */
  cancelled: boolean
}

/** A service parsed from compose YAML. */
export interface ComposeService {
  /** Service name. */
  name: string
  /** Image reference when declared. */
  image?: string | null
  /** Whether the service has a build section. */
  build: boolean
  /** Declared port mappings. */
  ports: string[]
  /** Dependency service names. */
  dependsOn: string[]
}

/** Project env file record. */
export interface EnvFile {
  /** Env file id. */
  id: string
  /** Owning project id. */
  projectId: string
  /** File name written on the host. */
  name: string
  /** File contents. */
  content: string
  /** Whether this is the default env file. */
  isDefault: boolean
  /** Last update timestamp. */
  updatedAt: string
}

/** Input payload for saving an env file. */
export interface EnvFileInput {
  /** Existing env file id when editing. */
  id?: string
  /** File name on the host. */
  name: string
  /** File contents. */
  content: string
  /** Whether to mark as default. */
  isDefault: boolean
}

/** Deployment status values. */
export type DeploymentStatus = 'running' | 'success' | 'failed' | 'cancelled'

/** Deployment history entry without its log. */
export interface DeploymentSummary {
  /** Deployment id. */
  id: string
  /** Project id. */
  projectId: string
  /** Project name when joined by the backend. */
  projectName?: string | null
  /** Target service for service scoped operations. */
  service?: string | null
  /** Action key. */
  action: string
  /** Current status. */
  status: DeploymentStatus | string
  /** Error summary when failed. */
  error?: string | null
  /** Start timestamp. */
  startedAt: string
  /** Finish timestamp. */
  finishedAt?: string | null
  /** Duration in milliseconds. */
  durationMs?: number | null
}

/** Full deployment record including captured log. */
export interface Deployment extends DeploymentSummary {
  /** Captured stdout/stderr log. */
  log: string
  /** Env file ids used by the operation. */
  envFileIds: string[]
}

/** A deployment project with hydrated env files and services. */
export interface Project {
  /** Project id. */
  id: string
  /** Display name. */
  name: string
  /** Compose project name and URL slug. */
  slug: string
  /** Description. */
  description: string
  /** Target host id. */
  hostId: string
  /** Working directory on the target host. */
  workDir: string
  /** Compose file name. */
  composeFilename: string
  /** Compose YAML content. */
  composeYaml: string
  /** Selected env file ids. */
  selectedEnvIds: string[]
  /** Env files belonging to the project. */
  envFiles: EnvFile[]
  /** Parsed compose services. */
  services: ComposeService[]
  /** Most recent deployment. */
  lastDeployment?: DeploymentSummary | null
  /** Creation timestamp. */
  createdAt: string
  /** Last update timestamp. */
  updatedAt: string
}

/** Input payload for creating or updating a project. */
export interface ProjectInput {
  /** Display name. */
  name: string
  /** Description. */
  description: string
  /** Target host id. */
  hostId: string
  /** Working directory (empty uses backend default). */
  workDir: string
  /** Compose file name (empty uses default). */
  composeFilename: string
  /** Compose YAML content. */
  composeYaml: string
  /** Selected env file ids. */
  selectedEnvIds?: string[]
}

/** One folder or file inside a project's working directory on a host. */
export interface ProjectFileEntry {
  /** File or folder name without any directory prefix. */
  name: string
  /** Path relative to the project working directory using `/` separators. */
  path: string
  /** True when the entry is (or links to) a directory. */
  isDir: boolean
  /** True when the entry itself is a symbolic link. */
  isSymlink: boolean
  /** File size in bytes (`0` for folders). */
  size: number
  /** Last modification time as Unix epoch milliseconds. */
  modifiedAt: number | null
}

/** Directory listing inside a project's working directory on a host. */
export interface ProjectFileListing {
  /** Resolved absolute path that was listed on the host. */
  resolvedPath: string
  /** Relative path that was listed (empty string for the working directory root). */
  path: string
  /** False when the folder does not exist on the host yet. */
  exists: boolean
  /** Folder and file entries sorted folders first. */
  entries: ProjectFileEntry[]
}

/** Bounded, read-only text preview of one project file on a host. */
export interface ProjectFilePreview {
  /** File name. */
  name: string
  /** Path relative to the project working directory. */
  path: string
  /** UTF-8 text contents when the file is textual; empty for binary files. */
  content: string
  /** True when the file looks binary and has no text preview. */
  binary: boolean
  /** True when only the leading bytes of a larger file are included. */
  truncated: boolean
  /** Full size of the file in bytes. */
  size: number
}

/** Result of a project working-directory mutation. */
export interface ProjectFileMutationResult {
  /** Relative paths affected by the operation. */
  paths: string[]
  /** Short success summary for the UI. */
  message: string
}

/** Local filesystem paths prepared for native drag-out to this PC. */
export interface ProjectFileDragOut {
  /** Absolute local paths that the desktop can drop as real files or folders. */
  localPaths: string[]
  /** Absolute local path of the preview icon used by native drag-out. */
  iconPath: string
}

/** Live project status returned by compose ps. */
export interface ProjectStatus {
  /** Whether the compose command succeeded. */
  ok: boolean
  /** Raw compose ps rows. */
  services: Record<string, unknown>[]
  /** Error text when the command failed. */
  error?: string | null
}

/** Options controlling deploy and compose actions. */
export interface DeployOptions {
  /** Pass `--build`. */
  build?: boolean
  /** Pass `--pull always`. */
  pull?: boolean
  /** Pass `--no-deps`. */
  noDeps?: boolean
  /** Pass `--remove-orphans`. */
  removeOrphans?: boolean
  /** Pass `--force-recreate`. */
  forceRecreate?: boolean
  /** Remove volumes on `down`. */
  removeVolumes?: boolean
  /** Replica count for scaling. */
  scale?: number | null
}

/** Managed or discovered compose stack on a host. */
export interface StackInfo {
  /** Managed stack id when stored by DeployDev. */
  id?: string | null
  /** Display name. */
  name: string
  /** Compose project name. */
  projectName: string
  /** Whether the stack is managed by DeployDev. */
  managed: boolean
  /** Live status text. */
  status: string
  /** Config files reported by Docker. */
  configFiles: string
  /** Working directory for managed stacks. */
  workDir?: string | null
  /** Compose YAML for managed stacks. */
  composeYaml?: string | null
  /** Env content for managed stacks. */
  envContent?: string | null
  /** Compose file name for managed stacks. */
  composeFilename?: string | null
  /** Host id. */
  hostId: string
}

/** Input payload for saving a managed stack. */
export interface StackInput {
  /** Existing stack id when editing. */
  id?: string
  /** Target host id. */
  hostId: string
  /** Display name. */
  name: string
  /** Compose project name. */
  projectName: string
  /** Working directory. */
  workDir: string
  /** Compose file name. */
  composeFilename: string
  /** Compose YAML content. */
  composeYaml: string
  /** Optional `.env` content. */
  envContent: string
}

/** Result of a stack compose operation. */
export interface StackRunResult {
  /** Whether the command succeeded. */
  ok: boolean
  /** Captured output. */
  log: string
  /** Process exit code. */
  exitCode: number
}

/** Color theme key for the app shell. */
export type AppTheme = 'dark' | 'light'

/** Interface language code. */
export type AppLanguage = 'en' | 'ar'

/** Persisted application settings. */
export interface AppSettings {
  /** Base directory for managed files on hosts. */
  baseDir: string
  /** Polling interval in milliseconds. */
  pollInterval: number
  /** Accent color key. */
  accent: string
  /** Color theme key. */
  theme: AppTheme
  /** Interface language code. */
  language: AppLanguage
  /** Tail lines requested for log following. */
  logLines: number
  /** Require confirmation for destructive operations. */
  confirmDestructive: boolean
}

/** Whether app lock is configured and whether the current session is locked. */
export interface AppLockState {
  /** True when a password has been configured for app lock. */
  enabled: boolean
  /** True when the current session requires the password before use. */
  locked: boolean
}

/** Form payload for creating a container with `docker run -d`. */
export interface RunContainerInput {
  /** Image reference. */
  image: string
  /** Optional container name. */
  name?: string
  /** Port mappings such as `8080:80`. */
  ports: string[]
  /** Environment variables in `KEY=VALUE` form. */
  env: string[]
  /** Volume mappings. */
  volumes: string[]
  /** Restart policy. */
  restartPolicy?: string
  /** Network name. */
  network?: string
  /** Optional command override. */
  command?: string
}

/** Image on a Docker host, grouped by image id with every tag reference. */
export interface DockerImage {
  /** Full image id as reported by Docker (`sha256:...`). */
  id: string
  /** Short display id without the algorithm prefix. */
  shortId: string
  /** All tag references pointing at this image, e.g. `nginx:alpine`. */
  tags: string[]
  /** Content digest when reported by Docker. */
  digest: string
  /** Display size such as `142MB`. */
  size: string
  /** Relative creation age when available. */
  created: string
  /** Number of containers using the image, as reported by Docker. */
  containers: string
}

/** Result of cloning an image from one host to another. */
export interface CloneImageResult {
  /** True when the destination already had the image and no transfer ran. */
  skipped: boolean
  /** Human readable outcome message. */
  message: string
  /** Canonical source image id (`sha256:...`). */
  imageId: string
  /** Tag references associated with the source image. */
  tags: string[]
}

/** One Docker network currently attached to a container. */
export interface ContainerNetworkAttachment {
  /** Network name used by Docker CLI. */
  name: string
  /** Network id reported by inspect. */
  networkId: string
  /** IPv4 address on this network, without prefix length. */
  ipAddress: string
  /** IPv4 prefix length when reported. */
  ipPrefixLen: string
  /** Gateway address on this network. */
  gateway: string
  /** DNS aliases assigned on this network. */
  aliases: string[]
  /** MAC address of the endpoint. */
  macAddress: string
}

/** One container currently attached to a Docker network. */
export interface NetworkMember {
  /** Full container id used as the inspect map key. */
  id: string
  /** Container name without a leading slash. */
  name: string
  /** IPv4 address with optional CIDR suffix. */
  ipv4: string
  /** IPv6 address with optional CIDR suffix. */
  ipv6: string
  /** Endpoint MAC address. */
  macAddress: string
}

/** Normalized live service row derived from compose ps output. */
export interface LiveService {
  /** Container name. */
  name: string
  /** Compose service name. */
  service: string
  /** Normalized state (running, exited, ...). */
  state: string
  /** Health status when declared. */
  health: string
  /** Image reference. */
  image: string
  /** Human readable port list. */
  ports: string
  /** Raw status text. */
  status: string
}
