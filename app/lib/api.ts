/**
 * @file Typed wrappers around every Tauri backend command.
 *
 * Centralizes command names, argument shapes and stream channel plumbing so
 * views and stores never call `invoke` directly. Every streaming helper wraps
 * the callback into a Tauri `Channel` and returns the command promise.
 *
 * @module lib/api
 * @author Eng.Adel
 * @since 2026-12-30
 * @lastModified 2027-01-02T11:50:00+03:00
 *
 * @changelog
 *   - 2027-01-02T11:50:00+03:00 | by AI Agent | Added inspect, connect and disconnect wrappers for Docker network membership
 *   - 2027-01-01T13:55:00Z | by AI Agent | Added project file manager wrappers for create, rename, move, delete, upload, download and drag-out staging
 *   - 2026-12-31T06:58:20Z | by AI Agent | Added listProjectFiles and readProjectFile wrappers for browsing the project working directory on a host
 *   - 2026-12-31T02:00:47Z | by AI Agent | Renamed app and project from DeplyDev to DeployDev
 *   - 2026-12-31T01:03:26Z | by Eng.Adel Agent | Added app lock state, enable, change, disable, lock and unlock command wrappers
 *   - 2026-12-31T00:47:25Z | by Eng.Adel Agent | Added cloneImage wrapper for copying images between hosts
 *   - 2026-12-31T00:38:15Z | by Eng.Adel Agent | Added image import/export and tag add/retag/untag command wrappers
 *   - 2026-12-30T21:23:56Z | by Eng.Adel Agent | Added execContainer streaming wrapper for running shell commands inside containers
 *   - 2026-12-30T10:20:00Z | by Eng.Adel Agent | Added optional sync flag to getProjectStatus so compose files can be written before querying
 *   - 2026-12-30T10:00:00Z | by Eng.Adel Agent | Added typed invoke wrappers for hosts, docker resources, projects, stacks, settings and streaming commands
 */
import { Channel, invoke } from '@tauri-apps/api/core'
import type {
  AppLockState,
  AppSettings,
  CloneImageResult,
  DeployOptions,
  Deployment,
  DeploymentSummary,
  EnvFile,
  EnvFileInput,
  ExecOutcome,
  Host,
  HostInput,
  HostStats,
  HostSummary,
  LogChunk,
  Project,
  ProjectFileDragOut,
  ProjectFileListing,
  ProjectFileMutationResult,
  ProjectFilePreview,
  ProjectInput,
  ProjectStatus,
  RunContainerInput,
  StackInfo,
  StackInput,
  StackRunResult,
  TestResult,
} from './types'

/**
 * Creates a Tauri channel bound to a callback.
 *
 * @private
 * @param {(message: T) => void} onMessage - Callback receiving each chunk.
 * @returns {Channel<T>} Channel ready to pass to a command.
 */
function makeChannel<T>(onMessage: (message: T) => void): Channel<T> {
  const channel = new Channel<T>()
  channel.onmessage = onMessage
  return channel
}

/* ------------------------------ Operations ------------------------------ */

/**
 * Cancels a running streaming operation (logs, pull, deploy or stack action).
 *
 * @param {string} opId - Operation id passed when the operation started.
 * @returns {Promise<void>} Resolves when the cancellation signal was sent.
 */
export function cancelOperation(opId: string): Promise<void> {
  return invoke('cancel_operation', { opId })
}

/* -------------------------------- Hosts --------------------------------- */

/**
 * Tests a host configuration, probing SSH and the Docker daemon.
 *
 * @param {HostInput} input - Host form payload.
 * @returns {Promise<TestResult>} Reachability, Docker version and SSH fingerprint.
 */
export function testHost(input: HostInput): Promise<TestResult> {
  return invoke('test_host', { input })
}

/**
 * Lists all configured hosts.
 *
 * @returns {Promise<Host[]>} Host records without secrets.
 */
export function listHosts(): Promise<Host[]> {
  return invoke('list_hosts')
}

/**
 * Creates or updates a host and stores credentials securely.
 *
 * @param {HostInput} input - Host payload.
 * @returns {Promise<Host>} Saved host record.
 */
export function saveHost(input: HostInput): Promise<Host> {
  return invoke('save_host', { input })
}

/**
 * Deletes a host and its related projects, stacks and secrets.
 *
 * @param {string} hostId - Host identifier.
 * @returns {Promise<void>} Resolves when deleted.
 */
export function deleteHost(hostId: string): Promise<void> {
  return invoke('delete_host', { hostId })
}

/**
 * Returns live availability and Docker version for a host.
 *
 * @param {string} hostId - Host identifier.
 * @returns {Promise<HostSummary>} Online state and version.
 */
export function getHostSummary(hostId: string): Promise<HostSummary> {
  return invoke('get_host_summary', { hostId })
}

/**
 * Loads aggregated Docker statistics for a host.
 *
 * @param {string} hostId - Host identifier.
 * @returns {Promise<HostStats>} Counts, disk usage and docker info.
 */
export function hostStats(hostId: string): Promise<HostStats> {
  return invoke('host_stats', { hostId })
}

/* ------------------------------ Containers ------------------------------ */

/**
 * Lists all containers on a host.
 *
 * @param {string} hostId - Host identifier.
 * @returns {Promise<Record<string, unknown>[]>} Raw container rows.
 */
export function listContainers(hostId: string): Promise<Record<string, unknown>[]> {
  return invoke('list_containers', { hostId })
}

/**
 * Loads a one-shot stats snapshot for containers on a host.
 *
 * @param {string} hostId - Host identifier.
 * @returns {Promise<Record<string, unknown>[]>} Raw `docker stats` rows.
 */
export function listContainerStats(hostId: string): Promise<Record<string, unknown>[]> {
  return invoke('list_container_stats', { hostId })
}

/**
 * Applies a lifecycle action to a container.
 *
 * @param {string} hostId - Host identifier.
 * @param {string} containerId - Container id or name.
 * @param {string} action - Action such as `start`, `stop`, `restart`, `remove`.
 * @returns {Promise<string>} Docker CLI output.
 */
export function containerAction(hostId: string, containerId: string, action: string): Promise<string> {
  return invoke('container_action', { hostId, containerId, action })
}

/**
 * Fetches the full `docker inspect` object for a container.
 *
 * @param {string} hostId - Host identifier.
 * @param {string} containerId - Container id or name.
 * @returns {Promise<Record<string, unknown>>} Inspect object.
 */
export function inspectContainer(hostId: string, containerId: string): Promise<Record<string, unknown>> {
  return invoke('inspect_container', { hostId, containerId })
}

/**
 * Follows container logs and streams chunks to the callback until cancelled or ended.
 *
 * @param {string} hostId - Host identifier.
 * @param {string} containerId - Container id or name.
 * @param {number} tail - Historical lines to include.
 * @param {string} opId - Operation id for cancellation.
 * @param {(chunk: LogChunk) => void} onChunk - Callback receiving log chunks.
 * @returns {Promise<void>} Resolves when the stream ends.
 */
export function streamContainerLogs(
  hostId: string,
  containerId: string,
  tail: number,
  opId: string,
  onChunk: (chunk: LogChunk) => void,
): Promise<void> {
  return invoke('stream_container_logs', {
    hostId,
    containerId,
    tail,
    opId,
    onChunk: makeChannel(onChunk),
  })
}

/**
 * Executes a shell command inside a running container and streams its output.
 *
 * @param {string} hostId - Host identifier.
 * @param {string} containerId - Container id or name.
 * @param {string} command - Shell command line to run inside the container.
 * @param {string} shell - Shell executable such as `sh` or `bash`.
 * @param {string} opId - Operation id for cancellation.
 * @param {(chunk: LogChunk) => void} onChunk - Callback receiving output chunks.
 * @returns {Promise<ExecOutcome>} Exit code, captured output and cancellation flag.
 */
export function execContainer(
  hostId: string,
  containerId: string,
  command: string,
  shell: string,
  opId: string,
  onChunk: (chunk: LogChunk) => void,
): Promise<ExecOutcome> {
  return invoke('exec_container', {
    hostId,
    containerId,
    command,
    shell,
    opId,
    onChunk: makeChannel(onChunk),
  })
}

/**
 * Starts a new detached container.
 *
 * @param {string} hostId - Host identifier.
 * @param {RunContainerInput} input - Container configuration.
 * @returns {Promise<string>} New container id.
 */
export function runContainer(hostId: string, input: RunContainerInput): Promise<string> {
  return invoke('run_container', { hostId, input })
}

/* -------------------------------- Images -------------------------------- */

/**
 * Lists images on a host.
 *
 * @param {string} hostId - Host identifier.
 * @returns {Promise<Record<string, unknown>[]>} Raw image rows.
 */
export function listImages(hostId: string): Promise<Record<string, unknown>[]> {
  return invoke('list_images', { hostId })
}

/**
 * Pulls an image while streaming progress chunks.
 *
 * @param {string} hostId - Host identifier.
 * @param {string} image - Image reference.
 * @param {string} opId - Operation id for cancellation.
 * @param {(chunk: LogChunk) => void} onChunk - Callback receiving progress output.
 * @returns {Promise<string>} Pull output on success.
 */
export function pullImage(
  hostId: string,
  image: string,
  opId: string,
  onChunk: (chunk: LogChunk) => void,
): Promise<string> {
  return invoke('pull_image', { hostId, image, opId, onChunk: makeChannel(onChunk) })
}

/**
 * Removes an image from a host.
 *
 * @param {string} hostId - Host identifier.
 * @param {string} imageId - Image id or reference.
 * @param {boolean} force - Force removal when in use.
 * @returns {Promise<string>} Docker CLI output.
 */
export function removeImage(hostId: string, imageId: string, force = false): Promise<string> {
  return invoke('image_action', { hostId, imageId, action: 'remove', force })
}

/**
 * Imports images from a local Docker archive into a host (`docker load`).
 *
 * @param {string} hostId - Host identifier.
 * @param {string} path - Local `.tar` archive path.
 * @returns {Promise<string>} Docker load output.
 */
export function importImage(hostId: string, path: string): Promise<string> {
  return invoke('import_image', { hostId, path })
}

/**
 * Exports an image from a host to a local Docker archive (`docker save`).
 *
 * @param {string} hostId - Host identifier.
 * @param {string} image - Image reference or id to save.
 * @param {string} path - Local destination file path.
 * @returns {Promise<string>} Summary of the exported archive.
 */
export function exportImage(hostId: string, image: string, path: string): Promise<string> {
  return invoke('export_image', { hostId, image, path })
}

/**
 * Adds a new tag pointing at an image.
 *
 * @param {string} hostId - Host identifier.
 * @param {string} source - Image id or existing reference.
 * @param {string} tag - New tag reference such as `repo/name:tag`.
 * @returns {Promise<string>} Docker CLI output.
 */
export function tagImage(hostId: string, source: string, tag: string): Promise<string> {
  return invoke('tag_image', { hostId, source, tag })
}

/**
 * Renames an existing image tag while keeping the image.
 *
 * @param {string} hostId - Host identifier.
 * @param {string} oldTag - Existing tag reference.
 * @param {string} newTag - Replacement tag reference.
 * @returns {Promise<string>} Summary of the retag operation.
 */
export function retagImage(hostId: string, oldTag: string, newTag: string): Promise<string> {
  return invoke('retag_image', { hostId, oldTag, newTag })
}

/**
 * Removes one tag from an image.
 *
 * @param {string} hostId - Host identifier.
 * @param {string} tag - Tag reference to remove.
 * @returns {Promise<string>} Docker CLI output.
 */
export function untagImage(hostId: string, tag: string): Promise<string> {
  return invoke('untag_image', { hostId, tag })
}

/**
 * Clones an image from one host to another, skipping when it already exists.
 *
 * @param {string} sourceHostId - Host id owning the source image.
 * @param {string} targetHostId - Destination host id.
 * @param {string} image - Image id or tag reference on the source host.
 * @returns {Promise<CloneImageResult>} Structured cloned or skipped result.
 */
export function cloneImage(
  sourceHostId: string,
  targetHostId: string,
  image: string,
): Promise<CloneImageResult> {
  return invoke('clone_image', { sourceHostId, targetHostId, image })
}

/* -------------------------------- System -------------------------------- */

/**
 * Runs a Docker prune operation.
 *
 * @param {string} hostId - Host identifier.
 * @param {string} kind - `containers`, `images`, `volumes`, `networks`, `builder` or `all`.
 * @returns {Promise<string>} Prune report.
 */
export function pruneSystem(hostId: string, kind: string): Promise<string> {
  return invoke('prune_system', { hostId, kind })
}

/**
 * Lists volumes on a host.
 *
 * @param {string} hostId - Host identifier.
 * @returns {Promise<Record<string, unknown>[]>} Raw volume rows.
 */
export function listVolumes(hostId: string): Promise<Record<string, unknown>[]> {
  return invoke('list_volumes', { hostId })
}

/**
 * Creates a named volume.
 *
 * @param {string} hostId - Host identifier.
 * @param {string} name - Volume name.
 * @returns {Promise<string>} Docker CLI output.
 */
export function createVolume(hostId: string, name: string): Promise<string> {
  return invoke('create_volume', { hostId, name })
}

/**
 * Removes a volume.
 *
 * @param {string} hostId - Host identifier.
 * @param {string} name - Volume name.
 * @returns {Promise<string>} Docker CLI output.
 */
export function removeVolume(hostId: string, name: string): Promise<string> {
  return invoke('remove_volume', { hostId, name })
}

/**
 * Lists networks on a host.
 *
 * @param {string} hostId - Host identifier.
 * @returns {Promise<Record<string, unknown>[]>} Raw network rows.
 */
export function listNetworks(hostId: string): Promise<Record<string, unknown>[]> {
  return invoke('list_networks', { hostId })
}

/**
 * Creates a Docker network.
 *
 * @param {string} hostId - Host identifier.
 * @param {string} name - Network name.
 * @param {string} driver - Optional driver such as `bridge`.
 * @returns {Promise<string>} Docker CLI output.
 */
export function createNetwork(hostId: string, name: string, driver?: string): Promise<string> {
  return invoke('create_network', { hostId, name, driver })
}

/**
 * Removes a Docker network.
 *
 * @param {string} hostId - Host identifier.
 * @param {string} networkId - Network id or name.
 * @returns {Promise<string>} Docker CLI output.
 */
export function removeNetwork(hostId: string, networkId: string): Promise<string> {
  return invoke('remove_network', { hostId, networkId })
}

/**
 * Fetches the full `docker network inspect` object for a network.
 *
 * @param {string} hostId - Host identifier.
 * @param {string} networkId - Network id or name.
 * @returns {Promise<Record<string, unknown>>} Inspect object including attached containers.
 */
export function inspectNetwork(hostId: string, networkId: string): Promise<Record<string, unknown>> {
  return invoke('inspect_network', { hostId, networkId })
}

/**
 * Connects a container to a Docker network.
 *
 * @param {string} hostId - Host identifier.
 * @param {string} network - Network id or name.
 * @param {string} containerId - Container id or name.
 * @param {string[]} [aliases] - Optional DNS aliases on user-defined networks.
 * @returns {Promise<string>} Docker CLI output.
 */
export function connectNetwork(
  hostId: string,
  network: string,
  containerId: string,
  aliases?: string[],
): Promise<string> {
  return invoke('connect_network', {
    hostId,
    network,
    containerId,
    aliases: aliases && aliases.length > 0 ? aliases : null,
  })
}

/**
 * Disconnects a container from a Docker network.
 *
 * @param {string} hostId - Host identifier.
 * @param {string} network - Network id or name.
 * @param {string} containerId - Container id or name.
 * @param {boolean} [force=false] - Pass `--force` when Docker refuses a normal disconnect.
 * @returns {Promise<string>} Docker CLI output.
 */
export function disconnectNetwork(
  hostId: string,
  network: string,
  containerId: string,
  force = false,
): Promise<string> {
  return invoke('disconnect_network', { hostId, network, containerId, force })
}

/**
 * Reads a text file from a host for importing existing stacks.
 *
 * @param {string} hostId - Host identifier.
 * @param {string} path - File path on the target host.
 * @returns {Promise<string>} File contents.
 */
export function readHostFile(hostId: string, path: string): Promise<string> {
  return invoke('read_host_file', { hostId, path })
}

/* ------------------------------- Projects ------------------------------- */

/**
 * Lists folders and files inside a project's working directory on its target host.
 *
 * @param {string} projectId - Project identifier.
 * @param {string} [path] - Folder path relative to the working directory; omit for the root.
 * @returns {Promise<ProjectFileListing>} Resolved path, existence flag and sorted entries.
 */
export function listProjectFiles(projectId: string, path?: string): Promise<ProjectFileListing> {
  return invoke('list_project_files', { projectId, path: path || null })
}

/**
 * Reads a bounded, read-only preview of one file inside a project's working directory.
 *
 * @param {string} projectId - Project identifier.
 * @param {string} path - File path relative to the working directory.
 * @returns {Promise<ProjectFilePreview>} Text preview plus binary, truncation and size metadata.
 */
export function readProjectFile(projectId: string, path: string): Promise<ProjectFilePreview> {
  return invoke('read_project_file', { projectId, path })
}

/**
 * Creates a folder inside a project's working directory.
 *
 * @param {string} projectId - Project identifier.
 * @param {string} parent - Parent folder relative path; empty for the root.
 * @param {string} name - New folder name.
 * @returns {Promise<ProjectFileMutationResult>} Created relative path and summary.
 */
export function createProjectFolder(
  projectId: string,
  parent: string,
  name: string,
): Promise<ProjectFileMutationResult> {
  return invoke('create_project_folder', { projectId, parent: parent || null, name })
}

/**
 * Renames a file or folder inside a project's working directory.
 *
 * @param {string} projectId - Project identifier.
 * @param {string} path - Existing relative path.
 * @param {string} newName - Replacement name without directories.
 * @param {boolean} [overwrite=false] - Replace a conflicting destination when true.
 * @returns {Promise<ProjectFileMutationResult>} New relative path and summary.
 */
export function renameProjectEntry(
  projectId: string,
  path: string,
  newName: string,
  overwrite = false,
): Promise<ProjectFileMutationResult> {
  return invoke('rename_project_entry', { projectId, path, newName, overwrite })
}

/**
 * Moves one or more working-directory entries into a destination folder.
 *
 * @param {string} projectId - Project identifier.
 * @param {string[]} paths - Relative paths to move.
 * @param {string} dest - Destination folder relative path; empty for the root.
 * @param {boolean} [overwrite=false] - Replace conflicting destination entries when true.
 * @returns {Promise<ProjectFileMutationResult>} Destination relative paths and summary.
 */
export function moveProjectEntries(
  projectId: string,
  paths: string[],
  dest: string,
  overwrite = false,
): Promise<ProjectFileMutationResult> {
  return invoke('move_project_entries', { projectId, paths, dest: dest || null, overwrite })
}

/**
 * Deletes one or more files or folders inside a project's working directory.
 *
 * @param {string} projectId - Project identifier.
 * @param {string[]} paths - Relative paths to delete.
 * @returns {Promise<ProjectFileMutationResult>} Deleted relative paths and summary.
 */
export function deleteProjectEntries(
  projectId: string,
  paths: string[],
): Promise<ProjectFileMutationResult> {
  return invoke('delete_project_entries', { projectId, paths })
}

/**
 * Uploads local files and folders from this PC into a project's working directory.
 *
 * @param {string} projectId - Project identifier.
 * @param {string[]} localPaths - Absolute paths on this PC.
 * @param {string} dest - Destination folder relative path; empty for the root.
 * @param {boolean} [overwrite=false] - Replace conflicting destination entries when true.
 * @returns {Promise<ProjectFileMutationResult>} Uploaded destination relative paths and summary.
 */
export function uploadProjectPaths(
  projectId: string,
  localPaths: string[],
  dest: string,
  overwrite = false,
): Promise<ProjectFileMutationResult> {
  return invoke('upload_project_paths', {
    projectId,
    localPaths,
    dest: dest || null,
    overwrite,
  })
}

/**
 * Downloads working-directory files and folders to a folder on this PC.
 *
 * @param {string} projectId - Project identifier.
 * @param {string[]} paths - Relative working-directory paths to download.
 * @param {string} localDir - Destination folder on this PC.
 * @param {boolean} [overwrite=false] - Replace conflicting local entries when true.
 * @returns {Promise<ProjectFileMutationResult>} Downloaded relative paths and summary.
 */
export function downloadProjectPaths(
  projectId: string,
  paths: string[],
  localDir: string,
  overwrite = false,
): Promise<ProjectFileMutationResult> {
  return invoke('download_project_paths', { projectId, paths, localDir, overwrite })
}

/**
 * Stages selected working-directory entries as local paths for native drag-out.
 *
 * @param {string} projectId - Project identifier.
 * @param {string[]} paths - Relative working-directory paths to drag out.
 * @returns {Promise<ProjectFileDragOut>} Local absolute paths ready for native drag.
 */
export function prepareProjectDragOut(projectId: string, paths: string[]): Promise<ProjectFileDragOut> {
  return invoke('prepare_project_drag_out', { projectId, paths })
}

/**
 * Lists all projects.
 *
 * @returns {Promise<Project[]>} Hydrated projects.
 */
export function listProjects(): Promise<Project[]> {
  return invoke('list_projects')
}

/**
 * Loads a project by id.
 *
 * @param {string} projectId - Project identifier.
 * @returns {Promise<Project>} Hydrated project.
 */
export function getProject(projectId: string): Promise<Project> {
  return invoke('get_project', { projectId })
}

/**
 * Creates a project.
 *
 * @param {ProjectInput} input - Project payload.
 * @returns {Promise<Project>} Created project.
 */
export function createProject(input: ProjectInput): Promise<Project> {
  return invoke('create_project', { input })
}

/**
 * Updates a project.
 *
 * @param {string} projectId - Project identifier.
 * @param {ProjectInput} input - Updated project payload.
 * @returns {Promise<Project>} Updated project.
 */
export function updateProject(projectId: string, input: ProjectInput): Promise<Project> {
  return invoke('update_project', { projectId, input })
}

/**
 * Deletes a project with its env files and deployment history.
 *
 * @param {string} projectId - Project identifier.
 * @returns {Promise<void>} Resolves when deleted.
 */
export function deleteProject(projectId: string): Promise<void> {
  return invoke('delete_project', { projectId })
}

/**
 * Creates or updates an env file for a project.
 *
 * @param {string} projectId - Owning project id.
 * @param {EnvFileInput} input - Env file payload.
 * @returns {Promise<EnvFile>} Saved env file.
 */
export function saveEnvFile(projectId: string, input: EnvFileInput): Promise<EnvFile> {
  return invoke('save_env_file', { projectId, input })
}

/**
 * Deletes an env file.
 *
 * @param {string} envFileId - Env file id.
 * @returns {Promise<void>} Resolves when deleted.
 */
export function deleteEnvFile(envFileId: string): Promise<void> {
  return invoke('delete_env_file', { envFileId })
}

/**
 * Deploys a project or one service while streaming output.
 *
 * @param {object} params - Deploy parameters.
 * @param {string} params.projectId - Project identifier.
 * @param {string|null} [params.service] - Target service for single-service deploys.
 * @param {string[]} params.envFileIds - Env files to apply.
 * @param {DeployOptions} params.options - Deploy flags.
 * @param {string} params.opId - Operation id for cancellation.
 * @param {(chunk: LogChunk) => void} params.onChunk - Callback receiving output chunks.
 * @returns {Promise<Deployment>} Completed deployment record.
 */
export function deployProject(params: {
  projectId: string
  service?: string | null
  envFileIds: string[]
  options: DeployOptions
  opId: string
  onChunk: (chunk: LogChunk) => void
}): Promise<Deployment> {
  return invoke('deploy_project', {
    projectId: params.projectId,
    service: params.service ?? null,
    envFileIds: params.envFileIds,
    options: params.options,
    opId: params.opId,
    onChunk: makeChannel(params.onChunk),
  })
}

/**
 * Runs a compose lifecycle action for a project while streaming output.
 *
 * @param {object} params - Action parameters.
 * @param {string} params.projectId - Project identifier.
 * @param {string} params.action - Action key.
 * @param {string|null} [params.service] - Optional service target.
 * @param {string[]} params.envFileIds - Env files to apply.
 * @param {DeployOptions} [params.options] - Action options.
 * @param {string} params.opId - Operation id for cancellation.
 * @param {(chunk: LogChunk) => void} params.onChunk - Callback receiving output chunks.
 * @returns {Promise<Deployment>} Completed deployment record.
 */
export function composeAction(params: {
  projectId: string
  action: string
  service?: string | null
  envFileIds: string[]
  options?: DeployOptions
  opId: string
  onChunk: (chunk: LogChunk) => void
}): Promise<Deployment> {
  return invoke('compose_action', {
    projectId: params.projectId,
    action: params.action,
    service: params.service ?? null,
    envFileIds: params.envFileIds,
    options: params.options ?? {},
    opId: params.opId,
    onChunk: makeChannel(params.onChunk),
  })
}

/**
 * Fetches live compose service status for a project.
 *
 * @param {string} projectId - Project identifier.
 * @param {string[]} [envFileIds] - Env file ids to apply.
 * @param {boolean} [sync] - When true, writes compose and env files to the host before querying.
 * @returns {Promise<ProjectStatus>} Status success flag and rows.
 */
export function getProjectStatus(projectId: string, envFileIds?: string[], sync = false): Promise<ProjectStatus> {
  return invoke('get_project_status', { projectId, envFileIds: envFileIds ?? null, sync })
}

/**
 * Follows logs for one service of a project.
 *
 * @param {object} params - Log parameters.
 * @param {string} params.projectId - Project identifier.
 * @param {string} params.service - Service name.
 * @param {number} params.tail - Historical lines to include.
 * @param {string[]} params.envFileIds - Env files to apply.
 * @param {string} params.opId - Operation id for cancellation.
 * @param {(chunk: LogChunk) => void} params.onChunk - Callback receiving log chunks.
 * @returns {Promise<void>} Resolves when the stream ends.
 */
export function serviceLogs(params: {
  projectId: string
  service: string
  tail: number
  envFileIds: string[]
  opId: string
  onChunk: (chunk: LogChunk) => void
}): Promise<void> {
  return invoke('service_logs', {
    projectId: params.projectId,
    service: params.service,
    tail: params.tail,
    envFileIds: params.envFileIds,
    opId: params.opId,
    onChunk: makeChannel(params.onChunk),
  })
}

/**
 * Lists deployment history for a project.
 *
 * @param {string} projectId - Project identifier.
 * @param {number} [limit] - Maximum rows.
 * @returns {Promise<DeploymentSummary[]>} Deployments newest first.
 */
export function listDeployments(projectId: string, limit = 50): Promise<DeploymentSummary[]> {
  return invoke('list_deployments', { projectId, limit })
}

/**
 * Loads a deployment with its captured log.
 *
 * @param {string} deploymentId - Deployment identifier.
 * @returns {Promise<Deployment>} Deployment record including log.
 */
export function getDeploymentLog(deploymentId: string): Promise<Deployment> {
  return invoke('get_deployment_log', { deploymentId })
}

/**
 * Lists recent deployments across every project.
 *
 * @param {number} [limit] - Maximum rows.
 * @returns {Promise<DeploymentSummary[]>} Recent deployments.
 */
export function listRecentDeployments(limit = 12): Promise<DeploymentSummary[]> {
  return invoke('list_recent_deployments', { limit })
}

/* -------------------------------- Stacks -------------------------------- */

/**
 * Lists managed and discovered stacks on a host.
 *
 * @param {string} hostId - Host identifier.
 * @returns {Promise<StackInfo[]>} Stacks with live status.
 */
export function listStacks(hostId: string): Promise<StackInfo[]> {
  return invoke('list_stacks', { hostId })
}

/**
 * Creates or updates a managed stack.
 *
 * @param {StackInput} input - Stack payload.
 * @returns {Promise<StackInfo>} Saved stack.
 */
export function saveStack(input: StackInput): Promise<StackInfo> {
  return invoke('save_stack', { input })
}

/**
 * Deletes a managed stack record.
 *
 * @param {string} stackId - Stack identifier.
 * @returns {Promise<void>} Resolves when deleted.
 */
export function deleteStack(stackId: string): Promise<void> {
  return invoke('delete_stack', { stackId })
}

/**
 * Runs a compose lifecycle action for a managed stack.
 *
 * @param {string} stackId - Stack identifier.
 * @param {string} action - `up`, `down`, `restart`, `stop` or `pull`.
 * @param {string} opId - Operation id for cancellation.
 * @param {(chunk: LogChunk) => void} onChunk - Callback receiving output chunks.
 * @returns {Promise<StackRunResult>} Operation result.
 */
export function stackAction(
  stackId: string,
  action: string,
  opId: string,
  onChunk: (chunk: LogChunk) => void,
): Promise<StackRunResult> {
  return invoke('stack_action', { stackId, action, opId, onChunk: makeChannel(onChunk) })
}

/**
 * Stops a compose stack discovered on a host outside DeployDev.
 *
 * @param {string} hostId - Host identifier.
 * @param {string} projectName - Compose project name.
 * @param {string} [configFile] - Compose config file path reported by Docker.
 * @param {string} opId - Operation id for cancellation.
 * @param {(chunk: LogChunk) => void} onChunk - Callback receiving output chunks.
 * @returns {Promise<StackRunResult>} Operation result.
 */
export function stopDiscoveredStack(
  hostId: string,
  projectName: string,
  configFile: string | undefined,
  opId: string,
  onChunk: (chunk: LogChunk) => void,
): Promise<StackRunResult> {
  return invoke('stop_discovered_stack', {
    hostId,
    projectName,
    configFile: configFile ?? null,
    opId,
    onChunk: makeChannel(onChunk),
  })
}

/* ------------------------------- Settings ------------------------------- */

/**
 * Loads application settings.
 *
 * @returns {Promise<AppSettings>} Stored settings.
 */
export function getSettings(): Promise<AppSettings> {
  return invoke('get_settings')
}

/**
 * Saves application settings.
 *
 * @param {AppSettings} settings - New settings.
 * @returns {Promise<AppSettings>} Normalized stored settings.
 */
export function saveSettings(settings: AppSettings): Promise<AppSettings> {
  return invoke('save_settings', { settings })
}

/* ------------------------------- App lock ------------------------------- */

/**
 * Reads whether app lock is configured and whether the session is locked.
 *
 * @returns {Promise<AppLockState>} Current lock state.
 */
export function getAppLockState(): Promise<AppLockState> {
  return invoke('get_app_lock_state')
}

/**
 * Enables app lock with a new password.
 *
 * @param {string} password - New app lock password (minimum 8 characters).
 * @returns {Promise<AppLockState>} Updated lock state.
 */
export function enableAppLock(password: string): Promise<AppLockState> {
  return invoke('enable_app_lock', { password })
}

/**
 * Changes the app lock password after verifying the current password.
 *
 * @param {string} currentPassword - Existing app lock password.
 * @param {string} newPassword - Replacement password.
 * @returns {Promise<AppLockState>} Updated lock state.
 */
export function changeAppLockPassword(
  currentPassword: string,
  newPassword: string,
): Promise<AppLockState> {
  return invoke('change_app_lock_password', { currentPassword, newPassword })
}

/**
 * Disables app lock after verifying the current password.
 *
 * @param {string} currentPassword - Existing app lock password.
 * @returns {Promise<AppLockState>} Updated lock state.
 */
export function disableAppLock(currentPassword: string): Promise<AppLockState> {
  return invoke('disable_app_lock', { currentPassword })
}

/**
 * Locks the current session when app lock is enabled.
 *
 * @returns {Promise<AppLockState>} Updated lock state.
 */
export function lockApp(): Promise<AppLockState> {
  return invoke('lock_app')
}

/**
 * Unlocks the current session with the app lock password.
 *
 * @param {string} password - App lock password.
 * @returns {Promise<AppLockState>} Updated lock state.
 */
export function unlockApp(password: string): Promise<AppLockState> {
  return invoke('unlock_app', { password })
}
