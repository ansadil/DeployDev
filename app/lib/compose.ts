/**
 * @file Compose service YAML helpers and form serializers.
 *
 * Parses project compose files, converts a single service mapping into a rich
 * form model covering common Compose attributes, rebuilds that mapping and
 * writes it back into the original YAML document while preserving comments and
 * unrelated top-level content. Also handles service renaming and removal.
 *
 * @module lib/compose
 * @author Eng.Adel
 * @since 2026-12-31
 * @lastModified 2026-12-31T07:24:21Z
 *
 * @changelog
 *   - 2026-12-31T07:24:21Z | by AI Agent | Added extractComposeEnvVariables to collect interpolation and pass-through environment variables from compose YAML for env file population
 *   - 2026-12-31T00:28:55Z | by Eng.Adel Agent | Added compose service list summary helper for live service manager rendering and cleaned rename reference handling
 *   - 2026-12-31T00:26:39Z | by Eng.Adel Agent | Added compose service form mapping and comment-preserving YAML service upsert/remove helpers for the project service UI
 */
import { isMap, isScalar, parse, parseDocument, stringify } from 'yaml'

/** Lightweight summary of a compose service for list rendering. */
export interface ComposeServiceSummary {
  /** Service key in the compose file. */
  name: string
  /** Image reference when declared. */
  image: string
  /** Whether the service has a build section. */
  build: boolean
  /** Declared port mappings. */
  ports: string[]
  /** Declared dependency service names. */
  dependsOn: string[]
}

/** One environment variable referenced by a compose file. */
export interface ComposeEnvVariable {
  /** Variable name as written in compose (without `$` or braces). */
  name: string
  /** Default value from `${VAR:-default}` or `${VAR-default}`, otherwise empty. */
  defaultValue: string
}

/** Mutable form model for creating or editing one compose service. */
export interface ServiceFormValues {
  /** Service key in the compose file. */
  name: string
  /** Image reference. */
  image: string
  /** Container name override. */
  containerName: string
  /** Restart policy. */
  restart: string
  /** Target platform. */
  platform: string
  /** Image pull policy. */
  pullPolicy: string
  /** Hostname inside the container. */
  hostname: string
  /** Domain name inside the container. */
  domainname: string
  /** User or uid:gid override. */
  user: string
  /** Working directory inside the container. */
  workingDir: string
  /** Command override as plain text or JSON array. */
  command: string
  /** Entrypoint override as plain text or JSON array. */
  entrypoint: string
  /** Network mode override. */
  networkMode: string
  /** IPC namespace mode. */
  ipc: string
  /** PID namespace mode. */
  pid: string
  /** UTS namespace mode. */
  uts: string
  /** User namespace mode. */
  usernsMode: string
  /** OCI runtime name. */
  runtime: string
  /** Container isolation technology. */
  isolation: string
  /** Stop signal. */
  stopSignal: string
  /** Stop grace period. */
  stopGracePeriod: string
  /** Shared memory size. */
  shmSize: string
  /** OOM score adjustment. */
  oomScoreAdj: string
  /** Allocate a pseudo-TTY. */
  tty: boolean
  /** Keep stdin open. */
  stdinOpen: boolean
  /** Run privileged. */
  privileged: boolean
  /** Mount root filesystem read-only. */
  readOnly: boolean
  /** Run an init process. */
  init: boolean
  /** Disable OOM killer. */
  oomKillDisable: boolean
  /** Whether the service builds an image. */
  buildEnabled: boolean
  /** Build context path or URL. */
  buildContext: string
  /** Dockerfile path relative to context. */
  buildDockerfile: string
  /** Build args in KEY=VALUE lines. */
  buildArgs: string
  /** Build target stage. */
  buildTarget: string
  /** Build network mode. */
  buildNetwork: string
  /** Build labels in KEY=VALUE lines. */
  buildLabels: string
  /** Build without cache. */
  buildNoCache: boolean
  /** Always attempt to pull newer base images. */
  buildPull: boolean
  /** Published port mappings, one per line. */
  ports: string
  /** Exposed ports, one per line. */
  expose: string
  /** Environment variables in KEY=VALUE lines. */
  environment: string
  /** Env files, one per line. */
  envFile: string
  /** Volume mounts, one per line. */
  volumes: string
  /** Tmpfs paths, one per line. */
  tmpfs: string
  /** Volumes-from entries, one per line. */
  volumesFrom: string
  /** Labels in KEY=VALUE lines. */
  labels: string
  /** Annotations in KEY=VALUE lines. */
  annotations: string
  /** Dependency service names, one per line. */
  dependsOn: string
  /** Attached networks, one per line. */
  networks: string
  /** DNS servers, one per line. */
  dns: string
  /** DNS search domains, one per line. */
  dnsSearch: string
  /** DNS options, one per line. */
  dnsOpt: string
  /** Extra host entries, one per line. */
  extraHosts: string
  /** Link entries, one per line. */
  links: string
  /** External link entries, one per line. */
  externalLinks: string
  /** Healthcheck command form: CMD-SHELL, CMD or NONE. */
  healthTestKind: string
  /** Healthcheck command text. */
  healthTest: string
  /** Healthcheck interval. */
  healthInterval: string
  /** Healthcheck timeout. */
  healthTimeout: string
  /** Healthcheck retries. */
  healthRetries: string
  /** Healthcheck start period. */
  healthStartPeriod: string
  /** Healthcheck start interval. */
  healthStartInterval: string
  /** Disable the declared healthcheck. */
  healthDisable: boolean
  /** Deploy mode: replicated or global. */
  deployMode: string
  /** Deploy replica count. */
  replicas: string
  /** Deploy resource CPU limit. */
  cpusLimit: string
  /** Deploy resource memory limit. */
  memoryLimit: string
  /** Deploy resource CPU reservation. */
  cpusReservation: string
  /** Deploy resource memory reservation. */
  memoryReservation: string
  /** Deploy restart condition. */
  restartCondition: string
  /** Deploy restart delay. */
  restartDelay: string
  /** Deploy restart maximum attempts. */
  restartMaxAttempts: string
  /** Deploy restart evaluation window. */
  restartWindow: string
  /** Legacy CPU limit. */
  cpus: string
  /** Legacy memory limit. */
  memLimit: string
  /** Legacy memory reservation. */
  memReservation: string
  /** Legacy memory+swap limit. */
  memswapLimit: string
  /** Legacy CPU shares. */
  cpuShares: string
  /** Legacy CPU quota. */
  cpuQuota: string
  /** Legacy CPU set. */
  cpuset: string
  /** Legacy PID limit. */
  pidsLimit: string
  /** Logging driver. */
  logDriver: string
  /** Logging driver options in KEY=VALUE lines. */
  logOptions: string
  /** Added Linux capabilities, one per line. */
  capAdd: string
  /** Dropped Linux capabilities, one per line. */
  capDrop: string
  /** Security options, one per line. */
  securityOpt: string
  /** Sysctls in KEY=VALUE lines. */
  sysctls: string
  /** Devices, one per line. */
  devices: string
  /** Ulimits in name=soft:hard lines. */
  ulimits: string
  /** Profiles, one per line. */
  profiles: string
  /** Secrets, one per line. */
  secrets: string
  /** Configs, one per line. */
  configs: string
  /** Supplementary groups, one per line. */
  groupAdd: string
  /** Additional service attributes as a YAML mapping. */
  extraYaml: string
}

/** Top-level compose service keys managed by the structured form. */
const MANAGED_KEYS = new Set<string>([
  'image',
  'build',
  'container_name',
  'restart',
  'platform',
  'pull_policy',
  'hostname',
  'domainname',
  'user',
  'working_dir',
  'command',
  'entrypoint',
  'network_mode',
  'ipc',
  'pid',
  'uts',
  'userns_mode',
  'runtime',
  'isolation',
  'stop_signal',
  'stop_grace_period',
  'shm_size',
  'oom_score_adj',
  'tty',
  'stdin_open',
  'privileged',
  'read_only',
  'init',
  'oom_kill_disable',
  'ports',
  'expose',
  'environment',
  'env_file',
  'volumes',
  'tmpfs',
  'volumes_from',
  'labels',
  'annotations',
  'depends_on',
  'networks',
  'dns',
  'dns_search',
  'dns_opt',
  'extra_hosts',
  'links',
  'external_links',
  'healthcheck',
  'deploy',
  'cpus',
  'mem_limit',
  'mem_reservation',
  'memswap_limit',
  'cpu_shares',
  'cpu_quota',
  'cpuset',
  'pids_limit',
  'logging',
  'cap_add',
  'cap_drop',
  'security_opt',
  'sysctls',
  'devices',
  'ulimits',
  'profiles',
  'secrets',
  'configs',
  'group_add',
])

/** Build keys explicitly handled by the build section of the form. */
const MANAGED_BUILD_KEYS = new Set(['context', 'dockerfile', 'args', 'target', 'network', 'no_cache', 'pull', 'labels'])

/** Healthcheck keys explicitly handled by the health section of the form. */
const MANAGED_HEALTH_KEYS = new Set(['test', 'disable', 'interval', 'timeout', 'retries', 'start_period', 'start_interval'])

/** Deploy keys explicitly handled by the resources section of the form. */
const MANAGED_DEPLOY_KEYS = new Set(['mode', 'replicas', 'resources', 'restart_policy'])

/**
 * Coerces an unknown value into a plain record when possible.
 *
 * @param {unknown} value - Candidate value.
 * @returns {Record<string, unknown> | null} Plain object or null.
 */
function asRecord(value: unknown): Record<string, unknown> | null {
  if (value && typeof value === 'object' && !Array.isArray(value)) {
    return value as Record<string, unknown>
  }
  return null
}

/**
 * Renders a scalar or nested YAML value as display text.
 *
 * @param {unknown} value - Value to stringify.
 * @returns {string} Scalar text or YAML snippet.
 */
function scalarText(value: unknown): string {
  if (value === null || value === undefined) return ''
  if (typeof value === 'string') return value
  if (typeof value === 'number' || typeof value === 'boolean') return String(value)
  return stringify(value, { lineWidth: 0 }).trim()
}

/**
 * Joins a YAML sequence into newline-separated text for textarea fields.
 *
 * @param {unknown} value - Sequence value.
 * @returns {string} One entry per line.
 */
function listText(value: unknown): string {
  if (Array.isArray(value)) return value.map((item) => scalarText(item)).join('\n')
  if (typeof value === 'string') return value
  return ''
}

/**
 * Converts environment/label map or sequence values into KEY=VALUE lines.
 *
 * @param {unknown} value - Map or sequence value.
 * @returns {string} Newline-separated entries.
 */
function kvText(value: unknown): string {
  if (Array.isArray(value)) return value.map((item) => scalarText(item)).join('\n')
  const rec = asRecord(value)
  if (!rec) return ''
  return Object.entries(rec)
    .map(([key, val]) => (val === null || val === undefined ? key : `${key}=${scalarText(val)}`))
    .join('\n')
}

/**
 * Converts ulimits map values into editable name=soft:hard lines.
 *
 * @param {unknown} value - Ulimits mapping.
 * @returns {string} Newline-separated ulimit definitions.
 */
function ulimitsText(value: unknown): string {
  const rec = asRecord(value)
  if (!rec) return ''
  return Object.entries(rec)
    .map(([key, val]) => {
      const limit = asRecord(val)
      if (limit) {
        const soft = scalarText(limit.soft)
        const hard = scalarText(limit.hard)
        if (soft && hard) return `${key}=${soft}:${hard}`
        if (soft) return `${key}=${soft}`
        if (hard) return `${key}=${hard}`
        return key
      }
      const plain = scalarText(val)
      return plain ? `${key}=${plain}` : key
    })
    .join('\n')
}

/**
 * Formats compose port entries (short or long syntax) as port mapping lines.
 *
 * @param {unknown} value - Ports sequence.
 * @returns {string} Newline-separated mappings.
 */
function portsText(value: unknown): string {
  if (!Array.isArray(value)) return scalarText(value)
  return value
    .map((entry) => {
      if (entry === null || typeof entry !== 'object') return scalarText(entry)
      const row = entry as Record<string, unknown>
      const target = scalarText(row.target)
      const published = scalarText(row.published)
      const hostIp = scalarText(row.host_ip)
      const protocol = scalarText(row.protocol)
      let out = published ? `${published}:${target}` : target
      if (hostIp) out = `${hostIp}:${out}`
      if (protocol && protocol !== 'tcp') out = `${out}/${protocol}`
      return out
    })
    .filter((line) => line.length > 0)
    .join('\n')
}

/**
 * Formats compose volume entries (short or long syntax) as mount lines.
 *
 * @param {unknown} value - Volumes sequence.
 * @returns {string} Newline-separated mounts.
 */
function volumesText(value: unknown): string {
  if (!Array.isArray(value)) return scalarText(value)
  return value
    .map((entry) => {
      if (entry === null || typeof entry !== 'object') return scalarText(entry)
      const row = entry as Record<string, unknown>
      const source = scalarText(row.source)
      const target = scalarText(row.target)
      const type = scalarText(row.type)
      let out = source ? `${source}:${target}` : target
      if (row.read_only === true) out += ':ro'
      if (type === 'tmpfs' && !source) out = target
      return out
    })
    .filter((line) => line.length > 0)
    .join('\n')
}

/**
 * Formats depends_on values (sequence or mapping) as service names.
 *
 * @param {unknown} value - Depends_on declaration.
 * @returns {string} Newline-separated dependency names.
 */
function dependsOnText(value: unknown): string {
  const rec = asRecord(value)
  if (rec) return Object.keys(rec).join('\n')
  return listText(value)
}

/**
 * Formats networks values (sequence or mapping) as network names.
 *
 * @param {unknown} value - Networks declaration.
 * @returns {string} Newline-separated network names.
 */
function networksText(value: unknown): string {
  const rec = asRecord(value)
  if (rec) return Object.keys(rec).join('\n')
  return listText(value)
}

/**
 * Formats secrets/configs declarations as names.
 *
 * @param {unknown} value - Secrets or configs declaration.
 * @returns {string} Newline-separated entries.
 */
function namedResourceText(value: unknown): string {
  const rec = asRecord(value)
  if (rec) return Object.keys(rec).join('\n')
  return listText(value)
}

/**
 * Parses KEY=VALUE or KEY lines into a flat map while dropping blanks.
 *
 * @param {string} text - Textarea contents.
 * @returns {Record<string, string>} Parsed key/value map.
 */
function kvMapFromText(text: string): Record<string, string> {
  const out: Record<string, string> = {}
  for (const raw of text.split(/\r?\n/)) {
    const line = raw.trim()
    if (!line) continue
    const eq = line.indexOf('=')
    if (eq < 0) {
      out[line] = ''
    } else {
      const key = line.slice(0, eq).trim()
      if (key) out[key] = line.slice(eq + 1).trim()
    }
  }
  return out
}

/**
 * Parses textarea lines into trimmed non-empty strings.
 *
 * @param {string} text - Textarea contents.
 * @returns {string[]} Clean line array.
 */
function trimmedLines(text: string): string[] {
  return text
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter((line) => line.length > 0)
}

/**
 * Splits a shell-style command string into words while respecting quotes.
 *
 * @param {string} input - Command text.
 * @returns {string[]} Argument tokens.
 */
function splitShellWords(input: string): string[] {
  const out: string[] = []
  let current = ''
  let quote: string | null = null
  let escaping = false
  for (const ch of input.trim()) {
    if (escaping) {
      current += ch
      escaping = false
      continue
    }
    if (ch === '\\' && quote !== "'") {
      escaping = true
      continue
    }
    if (quote) {
      if (ch === quote) quote = null
      else current += ch
      continue
    }
    if (ch === '"' || ch === "'") {
      quote = ch
      continue
    }
    if (/\s/.test(ch)) {
      if (current) {
        out.push(current)
        current = ''
      }
      continue
    }
    current += ch
  }
  if (current) out.push(current)
  return out
}

/**
 * Parses a command/entrypoint field: JSON arrays stay exec-form arrays.
 *
 * @param {string} text - Form field text.
 * @returns {string | string[]} Compose command value.
 */
function commandValue(text: string): string | string[] {
  const trimmed = text.trim()
  if (trimmed.startsWith('[')) {
    try {
      const parsed = JSON.parse(trimmed) as unknown
      if (Array.isArray(parsed) && parsed.every((item) => typeof item === 'string')) {
        return parsed
      }
    } catch {
      // Fall back to a plain string command.
    }
  }
  return trimmed
}

/**
 * Returns an integer for numeric form fields, or the raw string otherwise.
 *
 * @param {string} text - Numeric input text.
 * @returns {number | string} Parsed number or string.
 */
function numberOrString(text: string): number | string {
  const trimmed = text.trim()
  if (/^-?\d+$/.test(trimmed)) return Number(trimmed)
  return trimmed
}

/**
 * Converts a YAML sequence into a display field, keeping JSON arrays intact.
 *
 * @param {unknown} value - Original command or entrypoint.
 * @returns {string} Form text.
 */
function commandText(value: unknown): string {
  if (Array.isArray(value)) return JSON.stringify(value)
  return scalarText(value)
}

/**
 * Copies unknown keys from an original object excluding managed keys.
 *
 * @param {Record<string, unknown> | null} source - Original mapping.
 * @param {Set<string>} managed - Keys handled elsewhere.
 * @returns {Record<string, unknown>} Preserved unknown keys.
 */
function copyUnknown(source: Record<string, unknown> | null, managed: Set<string>): Record<string, unknown> {
  const out: Record<string, unknown> = {}
  if (!source) return out
  for (const [key, value] of Object.entries(source)) {
    if (!managed.has(key)) out[key] = value
  }
  return out
}

/**
 * Parses ulimits textarea lines into a compose ulimits mapping.
 *
 * @param {string} text - Lines like `nofile=1024:2048`.
 * @returns {Record<string, unknown>} Ulimits mapping.
 */
function ulimitsFromText(text: string): Record<string, unknown> {
  const out: Record<string, unknown> = {}
  for (const line of trimmedLines(text)) {
    const eq = line.indexOf('=')
    if (eq <= 0) continue
    const key = line.slice(0, eq).trim()
    const value = line.slice(eq + 1).trim()
    if (!key || !value) continue
    const parts = value.split(':')
    if (parts.length === 2) {
      out[key] = { soft: numberOrString(parts[0]), hard: numberOrString(parts[1]) }
    } else {
      out[key] = numberOrString(value)
    }
  }
  return out
}

/**
 * Serializes existing unknown top-level keys into YAML for the advanced editor.
 *
 * @param {Record<string, unknown>} attrs - Original service mapping.
 * @returns {string} YAML snippet, or an empty string.
 */
function extraYamlFrom(attrs: Record<string, unknown>): string {
  const extra: Record<string, unknown> = {}
  for (const [key, value] of Object.entries(attrs)) {
    if (!MANAGED_KEYS.has(key)) extra[key] = value
  }
  if (Object.keys(extra).length === 0) return ''
  return stringify(extra, { lineWidth: 0 }).trimEnd()
}

/**
 * Creates an empty form model for a new service.
 *
 * @param {string} [name=''] - Initial service name.
 * @returns {ServiceFormValues} Blank form values.
 */
export function emptyServiceForm(name = ''): ServiceFormValues {
  return {
    name,
    image: '',
    containerName: '',
    restart: '',
    platform: '',
    pullPolicy: '',
    hostname: '',
    domainname: '',
    user: '',
    workingDir: '',
    command: '',
    entrypoint: '',
    networkMode: '',
    ipc: '',
    pid: '',
    uts: '',
    usernsMode: '',
    runtime: '',
    isolation: '',
    stopSignal: '',
    stopGracePeriod: '',
    shmSize: '',
    oomScoreAdj: '',
    tty: false,
    stdinOpen: false,
    privileged: false,
    readOnly: false,
    init: false,
    oomKillDisable: false,
    buildEnabled: false,
    buildContext: '',
    buildDockerfile: '',
    buildArgs: '',
    buildTarget: '',
    buildNetwork: '',
    buildLabels: '',
    buildNoCache: false,
    buildPull: false,
    ports: '',
    expose: '',
    environment: '',
    envFile: '',
    volumes: '',
    tmpfs: '',
    volumesFrom: '',
    labels: '',
    annotations: '',
    dependsOn: '',
    networks: '',
    dns: '',
    dnsSearch: '',
    dnsOpt: '',
    extraHosts: '',
    links: '',
    externalLinks: '',
    healthTestKind: 'CMD-SHELL',
    healthTest: '',
    healthInterval: '',
    healthTimeout: '',
    healthRetries: '',
    healthStartPeriod: '',
    healthStartInterval: '',
    healthDisable: false,
    deployMode: '',
    replicas: '',
    cpusLimit: '',
    memoryLimit: '',
    cpusReservation: '',
    memoryReservation: '',
    restartCondition: '',
    restartDelay: '',
    restartMaxAttempts: '',
    restartWindow: '',
    cpus: '',
    memLimit: '',
    memReservation: '',
    memswapLimit: '',
    cpuShares: '',
    cpuQuota: '',
    cpuset: '',
    pidsLimit: '',
    logDriver: '',
    logOptions: '',
    capAdd: '',
    capDrop: '',
    securityOpt: '',
    sysctls: '',
    devices: '',
    ulimits: '',
    profiles: '',
    secrets: '',
    configs: '',
    groupAdd: '',
    extraYaml: '',
  }
}

/**
 * Populates form values from an existing compose service mapping.
 *
 * @param {string} name - Service key.
 * @param {Record<string, unknown>} attrs - Parsed service attributes.
 * @returns {ServiceFormValues} Form model mirroring the service.
 */
export function serviceFormFromAttributes(name: string, attrs: Record<string, unknown>): ServiceFormValues {
  const form = emptyServiceForm(name)
  form.image = scalarText(attrs.image)
  form.containerName = scalarText(attrs.container_name)
  form.restart = scalarText(attrs.restart)
  form.platform = scalarText(attrs.platform)
  form.pullPolicy = scalarText(attrs.pull_policy)
  form.hostname = scalarText(attrs.hostname)
  form.domainname = scalarText(attrs.domainname)
  form.user = scalarText(attrs.user)
  form.workingDir = scalarText(attrs.working_dir)
  form.command = commandText(attrs.command)
  form.entrypoint = commandText(attrs.entrypoint)
  form.networkMode = scalarText(attrs.network_mode)
  form.ipc = scalarText(attrs.ipc)
  form.pid = scalarText(attrs.pid)
  form.uts = scalarText(attrs.uts)
  form.usernsMode = scalarText(attrs.userns_mode)
  form.runtime = scalarText(attrs.runtime)
  form.isolation = scalarText(attrs.isolation)
  form.stopSignal = scalarText(attrs.stop_signal)
  form.stopGracePeriod = scalarText(attrs.stop_grace_period)
  form.shmSize = scalarText(attrs.shm_size)
  form.oomScoreAdj = scalarText(attrs.oom_score_adj)
  form.tty = attrs.tty === true
  form.stdinOpen = attrs.stdin_open === true
  form.privileged = attrs.privileged === true
  form.readOnly = attrs.read_only === true
  form.init = attrs.init === true
  form.oomKillDisable = attrs.oom_kill_disable === true

  const build = attrs.build
  if (typeof build === 'string') {
    form.buildEnabled = true
    form.buildContext = build
  } else {
    const buildMap = asRecord(build)
    if (buildMap) {
      form.buildEnabled = true
      form.buildContext = scalarText(buildMap.context)
      form.buildDockerfile = scalarText(buildMap.dockerfile)
      form.buildArgs = kvText(buildMap.args)
      form.buildTarget = scalarText(buildMap.target)
      form.buildNetwork = scalarText(buildMap.network)
      form.buildLabels = kvText(buildMap.labels)
      form.buildNoCache = buildMap.no_cache === true
      form.buildPull = buildMap.pull === true
    }
  }

  form.ports = portsText(attrs.ports)
  form.expose = listText(attrs.expose)
  form.environment = kvText(attrs.environment)
  form.envFile = listText(attrs.env_file)
  form.volumes = volumesText(attrs.volumes)
  form.tmpfs = listText(attrs.tmpfs)
  form.volumesFrom = listText(attrs.volumes_from)
  form.labels = kvText(attrs.labels)
  form.annotations = kvText(attrs.annotations)
  form.dependsOn = dependsOnText(attrs.depends_on)
  form.networks = networksText(attrs.networks)
  form.dns = listText(attrs.dns)
  form.dnsSearch = listText(attrs.dns_search)
  form.dnsOpt = listText(attrs.dns_opt)
  form.extraHosts = listText(attrs.extra_hosts)
  form.links = listText(attrs.links)
  form.externalLinks = listText(attrs.external_links)

  const health = asRecord(attrs.healthcheck)
  if (health) {
    form.healthDisable = health.disable === true
    const test = health.test
    if (Array.isArray(test)) {
      const first = scalarText(test[0])
      if (first === 'NONE') {
        form.healthTestKind = 'NONE'
      } else if (first === 'CMD') {
        form.healthTestKind = 'CMD'
        form.healthTest = test.slice(1).map((item) => scalarText(item)).join(' ')
      } else if (first === 'CMD-SHELL') {
        form.healthTestKind = 'CMD-SHELL'
        form.healthTest = test.slice(1).map((item) => scalarText(item)).join(' ')
      } else {
        form.healthTestKind = 'CMD-SHELL'
        form.healthTest = test.map((item) => scalarText(item)).join(' ')
      }
    } else if (typeof test === 'string') {
      form.healthTestKind = 'CMD-SHELL'
      form.healthTest = test
    }
    form.healthInterval = scalarText(health.interval)
    form.healthTimeout = scalarText(health.timeout)
    form.healthRetries = scalarText(health.retries)
    form.healthStartPeriod = scalarText(health.start_period)
    form.healthStartInterval = scalarText(health.start_interval)
  }

  const deploy = asRecord(attrs.deploy)
  if (deploy) {
    form.deployMode = scalarText(deploy.mode)
    form.replicas = scalarText(deploy.replicas)
    const resources = asRecord(deploy.resources)
    const limits = resources ? asRecord(resources.limits) : null
    const reservations = resources ? asRecord(resources.reservations) : null
    if (limits) {
      form.cpusLimit = scalarText(limits.cpus)
      form.memoryLimit = scalarText(limits.memory)
    }
    if (reservations) {
      form.cpusReservation = scalarText(reservations.cpus)
      form.memoryReservation = scalarText(reservations.memory)
    }
    const policy = asRecord(deploy.restart_policy)
    if (policy) {
      form.restartCondition = scalarText(policy.condition)
      form.restartDelay = scalarText(policy.delay)
      form.restartMaxAttempts = scalarText(policy.max_attempts)
      form.restartWindow = scalarText(policy.window)
    }
  }

  form.cpus = scalarText(attrs.cpus)
  form.memLimit = scalarText(attrs.mem_limit)
  form.memReservation = scalarText(attrs.mem_reservation)
  form.memswapLimit = scalarText(attrs.memswap_limit)
  form.cpuShares = scalarText(attrs.cpu_shares)
  form.cpuQuota = scalarText(attrs.cpu_quota)
  form.cpuset = scalarText(attrs.cpuset)
  form.pidsLimit = scalarText(attrs.pids_limit)

  const logging = asRecord(attrs.logging)
  if (logging) {
    form.logDriver = scalarText(logging.driver)
    form.logOptions = kvText(logging.options)
  }

  form.capAdd = listText(attrs.cap_add)
  form.capDrop = listText(attrs.cap_drop)
  form.securityOpt = listText(attrs.security_opt)
  form.sysctls = kvText(attrs.sysctls)
  form.devices = listText(attrs.devices)
  form.ulimits = ulimitsText(attrs.ulimits)
  form.profiles = listText(attrs.profiles)
  form.secrets = namedResourceText(attrs.secrets)
  form.configs = namedResourceText(attrs.configs)
  form.groupAdd = listText(attrs.group_add)
  form.extraYaml = extraYamlFrom(attrs)
  return form
}

/**
 * Rebuilds a compose service mapping from the structured form model.
 *
 * Existing nested keys not exposed by the form (inside `build`, `deploy`,
 * `healthcheck` or `logging`) are preserved. Any YAML in the advanced field is
 * parsed and merged last, so it can override generated attributes.
 *
 * @param {ServiceFormValues} form - Form values.
 * @param {Record<string, unknown>} [original={}] - Original service mapping when editing.
 * @returns {Record<string, unknown>} Compose service attributes (without the service key).
 * @throws {Error} When the advanced attributes YAML is invalid or not a mapping.
 */
export function serviceAttributesFromForm(
  form: ServiceFormValues,
  original: Record<string, unknown> = {},
): Record<string, unknown> {
  const out: Record<string, unknown> = {}
  const put = (key: string, value: string): void => {
    const trimmed = value.trim()
    if (trimmed) out[key] = trimmed
  }

  put('image', form.image)
  put('container_name', form.containerName)
  put('restart', form.restart)
  put('platform', form.platform)
  put('pull_policy', form.pullPolicy)
  put('hostname', form.hostname)
  put('domainname', form.domainname)
  put('user', form.user)
  put('working_dir', form.workingDir)
  if (form.command.trim()) out.command = commandValue(form.command)
  if (form.entrypoint.trim()) out.entrypoint = commandValue(form.entrypoint)
  put('network_mode', form.networkMode)
  put('ipc', form.ipc)
  put('pid', form.pid)
  put('uts', form.uts)
  put('userns_mode', form.usernsMode)
  put('runtime', form.runtime)
  put('isolation', form.isolation)
  put('stop_signal', form.stopSignal)
  put('stop_grace_period', form.stopGracePeriod)
  put('shm_size', form.shmSize)
  put('oom_score_adj', form.oomScoreAdj)
  if (form.tty) out.tty = true
  if (form.stdinOpen) out.stdin_open = true
  if (form.privileged) out.privileged = true
  if (form.readOnly) out.read_only = true
  if (form.init) out.init = true
  if (form.oomKillDisable) out.oom_kill_disable = true

  if (form.buildEnabled) {
    const context = form.buildContext.trim()
    if (context) {
      const originalBuild = asRecord(original.build)
      const build: Record<string, unknown> = { context }
      if (form.buildDockerfile.trim()) build.dockerfile = form.buildDockerfile.trim()
      const buildArgs = kvMapFromText(form.buildArgs)
      if (Object.keys(buildArgs).length) build.args = buildArgs
      if (form.buildTarget.trim()) build.target = form.buildTarget.trim()
      if (form.buildNetwork.trim()) build.network = form.buildNetwork.trim()
      if (form.buildNoCache) build.no_cache = true
      if (form.buildPull) build.pull = true
      const buildLabels = kvMapFromText(form.buildLabels)
      if (Object.keys(buildLabels).length) build.labels = buildLabels
      Object.assign(build, copyUnknown(originalBuild, MANAGED_BUILD_KEYS))
      out.build = build
    }
  }

  const ports = trimmedLines(form.ports)
  if (ports.length) out.ports = ports
  const expose = trimmedLines(form.expose)
  if (expose.length) out.expose = expose
  const environment = trimmedLines(form.environment)
  if (environment.length) out.environment = environment
  const envFile = trimmedLines(form.envFile)
  if (envFile.length) out.env_file = envFile
  const volumes = trimmedLines(form.volumes)
  if (volumes.length) out.volumes = volumes
  const tmpfs = trimmedLines(form.tmpfs)
  if (tmpfs.length) out.tmpfs = tmpfs
  const volumesFrom = trimmedLines(form.volumesFrom)
  if (volumesFrom.length) out.volumes_from = volumesFrom
  const labels = kvMapFromText(form.labels)
  if (Object.keys(labels).length) out.labels = labels
  const annotations = kvMapFromText(form.annotations)
  if (Object.keys(annotations).length) out.annotations = annotations

  const dependsOn = trimmedLines(form.dependsOn)
  if (dependsOn.length) {
    const originalDeps = asRecord(original.depends_on)
    if (originalDeps) {
      const deps: Record<string, unknown> = {}
      for (const name of dependsOn) {
        deps[name] = originalDeps[name] ?? { condition: 'service_started' }
      }
      out.depends_on = deps
    } else {
      out.depends_on = dependsOn
    }
  }

  const networks = trimmedLines(form.networks)
  if (networks.length) {
    const originalNetworks = asRecord(original.networks)
    if (originalNetworks) {
      const netMap: Record<string, unknown> = {}
      for (const name of networks) {
        netMap[name] = originalNetworks[name] ?? null
      }
      out.networks = netMap
    } else {
      out.networks = networks
    }
  }

  const dns = trimmedLines(form.dns)
  if (dns.length) out.dns = dns
  const dnsSearch = trimmedLines(form.dnsSearch)
  if (dnsSearch.length) out.dns_search = dnsSearch
  const dnsOpt = trimmedLines(form.dnsOpt)
  if (dnsOpt.length) out.dns_opt = dnsOpt
  const extraHosts = trimmedLines(form.extraHosts)
  if (extraHosts.length) out.extra_hosts = extraHosts
  const links = trimmedLines(form.links)
  if (links.length) out.links = links
  const externalLinks = trimmedLines(form.externalLinks)
  if (externalLinks.length) out.external_links = externalLinks

  const originalHealth = asRecord(original.healthcheck)
  const health: Record<string, unknown> = copyUnknown(originalHealth, MANAGED_HEALTH_KEYS)
  if (form.healthDisable) health.disable = true
  if (form.healthTestKind === 'NONE') {
    health.test = ['NONE']
  } else if (form.healthTest.trim()) {
    if (form.healthTestKind === 'CMD') {
      health.test = ['CMD', ...splitShellWords(form.healthTest)]
    } else {
      health.test = ['CMD-SHELL', form.healthTest.trim()]
    }
  }
  if (form.healthInterval.trim()) health.interval = form.healthInterval.trim()
  if (form.healthTimeout.trim()) health.timeout = form.healthTimeout.trim()
  if (/^\d+$/.test(form.healthRetries.trim())) health.retries = Number(form.healthRetries.trim())
  if (form.healthStartPeriod.trim()) health.start_period = form.healthStartPeriod.trim()
  if (form.healthStartInterval.trim()) health.start_interval = form.healthStartInterval.trim()
  if (Object.keys(health).length) out.healthcheck = health

  const originalDeploy = asRecord(original.deploy)
  const deploy: Record<string, unknown> = copyUnknown(originalDeploy, MANAGED_DEPLOY_KEYS)
  if (form.deployMode.trim()) deploy.mode = form.deployMode.trim()
  if (/^\d+$/.test(form.replicas.trim())) deploy.replicas = Number(form.replicas.trim())
  const originalResources = asRecord(originalDeploy?.resources)
  const resources: Record<string, unknown> = copyUnknown(originalResources, new Set(['limits', 'reservations']))
  const limits: Record<string, unknown> = copyUnknown(asRecord(originalResources?.limits), new Set(['cpus', 'memory']))
  if (form.cpusLimit.trim()) limits.cpus = form.cpusLimit.trim()
  if (form.memoryLimit.trim()) limits.memory = form.memoryLimit.trim()
  if (Object.keys(limits).length) resources.limits = limits
  const reservations: Record<string, unknown> = copyUnknown(
    asRecord(originalResources?.reservations),
    new Set(['cpus', 'memory']),
  )
  if (form.cpusReservation.trim()) reservations.cpus = form.cpusReservation.trim()
  if (form.memoryReservation.trim()) reservations.memory = form.memoryReservation.trim()
  if (Object.keys(reservations).length) resources.reservations = reservations
  if (Object.keys(resources).length) deploy.resources = resources
  const originalPolicy = asRecord(originalDeploy?.restart_policy)
  const policy: Record<string, unknown> = copyUnknown(
    originalPolicy,
    new Set(['condition', 'delay', 'max_attempts', 'window']),
  )
  if (form.restartCondition.trim()) policy.condition = form.restartCondition.trim()
  if (form.restartDelay.trim()) policy.delay = form.restartDelay.trim()
  if (/^\d+$/.test(form.restartMaxAttempts.trim())) policy.max_attempts = Number(form.restartMaxAttempts.trim())
  if (form.restartWindow.trim()) policy.window = form.restartWindow.trim()
  if (Object.keys(policy).length) deploy.restart_policy = policy
  if (Object.keys(deploy).length) out.deploy = deploy

  put('cpus', form.cpus)
  put('mem_limit', form.memLimit)
  put('mem_reservation', form.memReservation)
  put('memswap_limit', form.memswapLimit)
  put('cpu_shares', form.cpuShares)
  put('cpu_quota', form.cpuQuota)
  put('cpuset', form.cpuset)
  if (form.pidsLimit.trim()) out.pids_limit = numberOrString(form.pidsLimit)

  const originalLogging = asRecord(original.logging)
  const logging: Record<string, unknown> = copyUnknown(originalLogging, new Set(['driver', 'options']))
  if (form.logDriver.trim()) logging.driver = form.logDriver.trim()
  const logOptions = kvMapFromText(form.logOptions)
  if (Object.keys(logOptions).length) logging.options = logOptions
  if (Object.keys(logging).length) out.logging = logging

  const capAdd = trimmedLines(form.capAdd)
  if (capAdd.length) out.cap_add = capAdd
  const capDrop = trimmedLines(form.capDrop)
  if (capDrop.length) out.cap_drop = capDrop
  const securityOpt = trimmedLines(form.securityOpt)
  if (securityOpt.length) out.security_opt = securityOpt
  const sysctls = kvMapFromText(form.sysctls)
  if (Object.keys(sysctls).length) out.sysctls = sysctls
  const devices = trimmedLines(form.devices)
  if (devices.length) out.devices = devices
  const ulimits = ulimitsFromText(form.ulimits)
  if (Object.keys(ulimits).length) out.ulimits = ulimits
  const profiles = trimmedLines(form.profiles)
  if (profiles.length) out.profiles = profiles
  const secrets = trimmedLines(form.secrets)
  if (secrets.length) out.secrets = secrets
  const configs = trimmedLines(form.configs)
  if (configs.length) out.configs = configs
  const groupAdd = trimmedLines(form.groupAdd)
  if (groupAdd.length) out.group_add = groupAdd

  const extra = form.extraYaml.trim()
  if (extra) {
    let parsed: unknown
    try {
      parsed = parse(extra)
    } catch (e: unknown) {
      const message = e instanceof Error ? e.message : String(e)
      throw new Error(`Additional attributes YAML is invalid: ${message}`)
    }
    if (parsed !== null && parsed !== undefined) {
      const extraRecord = asRecord(parsed)
      if (!extraRecord) throw new Error('Additional attributes must be a YAML mapping of service keys')
      Object.assign(out, extraRecord)
    }
  }
  return out
}

/**
 * Lists compose services from YAML for the services manager.
 *
 * Returns an empty list when the YAML is blank or invalid so the editor can
 * keep rendering while the user is mid-edit.
 *
 * @param {string} yamlText - Compose file contents.
 * @returns {ComposeServiceSummary[]} Services in declaration order.
 */
export function listComposeServices(yamlText: string): ComposeServiceSummary[] {
  let root: Record<string, unknown> | null = null
  try {
    root = asRecord(parse(yamlText || ''))
  } catch {
    return []
  }
  const services = root ? asRecord(root.services) : null
  if (!services) return []
  const out: ComposeServiceSummary[] = []
  for (const [name, raw] of Object.entries(services)) {
    const attrs = asRecord(raw) ?? {}
    let ports: string[] = []
    if (Array.isArray(attrs.ports)) {
      ports = attrs.ports
        .map((entry) => {
          if (entry === null || typeof entry !== 'object') return scalarText(entry)
          const row = entry as Record<string, unknown>
          const target = scalarText(row.target)
          const published = scalarText(row.published)
          return published ? `${published}:${target}` : target
        })
        .filter((line) => line.length > 0)
    }
    const deps = dependsOnText(attrs.depends_on)
      .split(/\r?\n/)
      .map((line) => line.trim())
      .filter((line) => line.length > 0)
    out.push({
      name,
      image: scalarText(attrs.image),
      build: attrs.build !== undefined && attrs.build !== null,
      ports,
      dependsOn: deps,
    })
  }
  return out
}

/**
 * Extracts environment variable names referenced by a compose file.
 *
 * Collects `${VAR}` / `$VAR` interpolation references from every parsed YAML
 * scalar and key (using defaults from `${VAR:-default}` and `${VAR-default}`
 * when present), plus pass-through keys in service `environment` and
 * `build.args` sequences or mappings that have no inline value. Order follows
 * first appearance and duplicate names are skipped. Invalid YAML falls back to
 * scanning the raw text for interpolation references.
 *
 * @param {string} yamlText - Compose file contents.
 * @returns {ComposeEnvVariable[]} Variable names with optional default values.
 */
export function extractComposeEnvVariables(yamlText: string): ComposeEnvVariable[] {
  /** Ordered variable defaults keyed by variable name. */
  const found = new Map<string, string>()

  /**
   * Records a variable reference, keeping the first non-empty default value.
   *
   * @private
   * @param {string} name - Variable name.
   * @param {string} value - Default value, or an empty string.
   * @returns {void}
   */
  const add = (name: string, value: string): void => {
    const key = name.trim()
    if (!/^[A-Za-z_][A-Za-z0-9_]*$/.test(key)) return
    if (!found.has(key)) {
      found.set(key, value)
      return
    }
    if (!found.get(key) && value) found.set(key, value)
  }

  /**
   * Scans one string for compose interpolation expressions.
   *
   * Skips `$$` escapes, resolves nested braces and recursively scans default or
   * alternate expressions so nested references are collected too.
   *
   * @private
   * @param {string} text - Scalar text or raw YAML fallback.
   * @returns {void}
   */
  const scan = (text: string): void => {
    let i = 0
    while (i < text.length) {
      const ch = text[i]
      if (ch !== '$') {
        i += 1
        continue
      }
      if (text[i + 1] === '$') {
        i += 2
        continue
      }
      if (text[i + 1] === '{') {
        let depth = 1
        let j = i + 2
        while (j < text.length) {
          if (text[j] === '{') depth += 1
          else if (text[j] === '}') {
            depth -= 1
            if (depth === 0) break
          }
          j += 1
        }
        const closed = depth === 0
        const inner = text.slice(i + 2, closed ? j : text.length)
        const match = /^([A-Za-z_][A-Za-z0-9_]*)(?:(:?[-?+])([\s\S]*))?$/.exec(inner)
        if (match) {
          const op = match[2] ?? ''
          const rest = match[3] ?? ''
          add(match[1], op === ':-' || op === '-' ? rest : '')
          if (rest.includes('$')) scan(rest)
        }
        i = closed ? j + 1 : text.length
        continue
      }
      const unbraced = /^[A-Za-z_][A-Za-z0-9_]*/.exec(text.slice(i + 1))
      if (unbraced) {
        add(unbraced[0], '')
        i += 1 + unbraced[0].length
      } else {
        i += 1
      }
    }
  }

  /**
   * Collects pass-through keys from a compose environment or build args node.
   *
   * Sequence items without `=` and mapping entries with a null or empty value
   * are read from the host environment, so they belong in an env file. Inline
   * `KEY=value` entries and mapping entries with explicit values are skipped.
   *
   * @private
   * @param {unknown} node - Sequence or mapping node.
   * @returns {void}
   */
  const collectPassThrough = (node: unknown): void => {
    if (Array.isArray(node)) {
      for (const item of node) {
        if (typeof item !== 'string') continue
        const key = item.trim()
        if (!key || key.includes('=')) continue
        add(key, '')
      }
      return
    }
    const rec = asRecord(node)
    if (!rec) return
    for (const [key, value] of Object.entries(rec)) {
      if (value === null || value === undefined || value === '') add(key, '')
    }
  }

  /**
   * Recursively scans every string scalar and mapping key in parsed YAML.
   *
   * @private
   * @param {unknown} value - Parsed YAML node.
   * @returns {void}
   */
  const walk = (value: unknown): void => {
    if (typeof value === 'string') {
      scan(value)
      return
    }
    if (Array.isArray(value)) {
      for (const item of value) walk(item)
      return
    }
    const rec = asRecord(value)
    if (!rec) return
    for (const [key, child] of Object.entries(rec)) {
      scan(key)
      walk(child)
    }
  }

  let root: Record<string, unknown> | null = null
  try {
    root = asRecord(parse(yamlText || ''))
  } catch {
    root = null
  }

  if (!root) {
    scan(yamlText || '')
  } else {
    walk(root)
    const services = asRecord(root.services)
    if (services) {
      for (const raw of Object.values(services)) {
        const attrs = asRecord(raw)
        if (!attrs) continue
        collectPassThrough(attrs.environment)
        const build = asRecord(attrs.build)
        if (build) collectPassThrough(build.args)
      }
    }
  }

  return [...found.entries()].map(([name, defaultValue]) => ({ name, defaultValue }))
}

/**
 * Extracts the raw attribute mapping of one service from compose YAML.
 *
 * @param {string} yamlText - Compose file contents.
 * @param {string} name - Service key.
 * @returns {Record<string, unknown>} Service mapping, or an empty object when missing.
 */
export function getComposeServiceAttributes(yamlText: string, name: string): Record<string, unknown> {
  const root = asRecord(parse(yamlText || ''))
  const services = root ? asRecord(root.services) : null
  return (services ? asRecord(services[name]) : null) ?? {}
}

/**
 * Adds, updates or renames a service in compose YAML while preserving comments.
 *
 * @param {string} yamlText - Original compose file contents.
 * @param {string | null} originalName - Existing service key when editing, otherwise null.
 * @param {string} name - New service key.
 * @param {Record<string, unknown>} attributes - Service attributes without the key.
 * @returns {string} Updated compose YAML.
 * @throws {Error} When the YAML is invalid, the service is missing or the key duplicates another service.
 */
export function upsertComposeService(
  yamlText: string,
  originalName: string | null,
  name: string,
  attributes: Record<string, unknown>,
): string {
  const doc = parseDocument(yamlText || 'services:\n')
  if (doc.errors.length > 0) throw new Error(`Invalid compose YAML: ${doc.errors[0].message}`)
  let services = doc.get('services', true) as any
  if (!services || !isMap(services)) {
    if (services !== undefined && services !== null) {
      throw new Error("'services' must be a mapping in the compose file")
    }
    doc.set('services', doc.createNode({}))
    services = doc.get('services', true) as any
  }
  const serviceNode = doc.createNode(attributes)
  const findPair = (key: string): any =>
    services.items.find((pair: any) => isScalar(pair.key) && String(pair.key.value) === key)
  const exists = (key: string): boolean => Boolean(findPair(key))

  if (originalName) {
    if (name !== originalName && exists(name)) throw new Error(`Service "${name}" already exists`)
    const pair = findPair(originalName)
    if (!pair) throw new Error(`Service "${originalName}" was not found in the compose file`)
    if (name !== originalName) {
      pair.key = doc.createNode(name)
      renameServiceReferences(services, originalName, name)
    }
    pair.value = serviceNode
  } else {
    if (exists(name)) throw new Error(`Service "${name}" already exists`)
    services.items.push(doc.createPair(name, serviceNode))
  }
  return doc.toString({ lineWidth: 0 })
}

/**
 * Updates other services' depends_on/links/volumes_from references after a rename.
 *
 * @private
 * @param {any} services - YAML services mapping node.
 * @param {string} oldName - Previous service key.
 * @param {string} newName - New service key.
 * @returns {void}
 */
function renameServiceReferences(services: any, oldName: string, newName: string): void {
  for (const pair of services.items) {
    const value = pair.value
    if (!isMap(value)) continue
    const svc = value as any
    for (const field of ['depends_on', 'links', 'volumes_from']) {
      const node = svc.items.find((item: any) => isScalar(item.key) && String(item.key.value) === field)?.value
      if (!node) continue
      if (node.items && Array.isArray(node.items)) {
        for (const item of node.items) {
          if (isScalar(item)) {
            if (String(item.value) === oldName) item.value = newName
            else if (field === 'links' && String(item.value).startsWith(`${oldName}:`)) {
              item.value = `${newName}:${String(item.value).slice(oldName.length + 1)}`
            }
          } else if (isMap(item)) {
            const itemPair = item.items.find((p: any) => isScalar(p.key) && String(p.key.value) === oldName)
            if (itemPair && isScalar(itemPair.key)) itemPair.key.value = newName
          }
        }
      } else {
        const mapping = node as { items?: any[] }
        if (Array.isArray(mapping.items)) {
          const pairToRename = mapping.items.find(
            (item: any) => isScalar(item.key) && String(item.key.value) === oldName,
          )
          if (pairToRename && isScalar(pairToRename.key)) pairToRename.key.value = newName
        }
      }
    }
  }
}

/**
 * Removes a service from compose YAML while preserving comments.
 *
 * @param {string} yamlText - Original compose file contents.
 * @param {string} name - Service key to delete.
 * @returns {string} Updated compose YAML.
 * @throws {Error} When the YAML is invalid.
 */
export function removeComposeService(yamlText: string, name: string): string {
  const doc = parseDocument(yamlText || 'services:\n')
  if (doc.errors.length > 0) throw new Error(`Invalid compose YAML: ${doc.errors[0].message}`)
  const services = doc.get('services', true) as any
  if (services && isMap(services)) {
    services.items = services.items.filter(
      (pair: any) => !(isScalar(pair.key) && String(pair.key.value) === name),
    )
  }
  return doc.toString({ lineWidth: 0 })
}
