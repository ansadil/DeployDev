/**
 * @file Parsers for Docker container and network inspect payloads.
 *
 * Turns `docker inspect` and `docker network inspect` objects into typed
 * attachment lists used by the container and network membership modals.
 * Empty or missing inspect maps become empty arrays so the UI can render
 * disconnected containers and unused networks without extra guards.
 *
 * @module lib/dockerNetworks
 * @author Eng.Adel
 * @since 2027-01-02
 * @lastModified 2027-01-02T11:50:00+03:00
 *
 * @changelog
 *   - 2027-01-02T11:50:00+03:00 | by AI Agent | Added inspect parsers for container network attachments, network members and alias input
 */
import type { ContainerNetworkAttachment, NetworkMember } from './types'

/**
 * Narrows an unknown inspect value to a plain object map.
 *
 * @private
 * @param {unknown} value - Raw inspect fragment.
 * @returns {Record<string, unknown> | null} Object map, or null when the value is not an object.
 */
function asRecord(value: unknown): Record<string, unknown> | null {
  if (!value || typeof value !== 'object' || Array.isArray(value)) return null
  return value as Record<string, unknown>
}

/**
 * Reads a string field from a raw Docker JSON object trying several key casings.
 *
 * @private
 * @param {Record<string, unknown>} row - Raw object.
 * @param {string[]} keys - Candidate keys.
 * @returns {string} First non-empty string value.
 */
function field(row: Record<string, unknown>, ...keys: string[]): string {
  for (const key of keys) {
    const value = row[key]
    if (value !== undefined && value !== null && value !== '') return String(value)
  }
  return ''
}

/**
 * Normalizes Docker alias values that may be null, a string or a string array.
 *
 * @param {unknown} value - Raw `Aliases` field from container inspect.
 * @returns {string[]} Trimmed unique aliases.
 */
export function parseAliases(value: unknown): string[] {
  const raw = Array.isArray(value) ? value : typeof value === 'string' ? [value] : []
  const out: string[] = []
  for (const item of raw) {
    const alias = String(item ?? '').trim()
    if (alias && !out.includes(alias)) out.push(alias)
  }
  return out
}

/**
 * Splits a free-text alias field into individual DNS aliases.
 *
 * Accepts commas, whitespace and newlines so users can paste one or many names.
 *
 * @param {string} raw - Alias input from the connect form.
 * @returns {string[]} Trimmed unique aliases.
 */
export function splitAliasInput(raw: string): string[] {
  return parseAliases(raw.split(/[\s,]+/))
}

/**
 * Reads every network currently attached to a container inspect payload.
 *
 * @param {Record<string, unknown>} inspect - `docker inspect` object for a container.
 * @returns {ContainerNetworkAttachment[]} Attachments sorted by network name.
 */
export function parseContainerNetworks(inspect: Record<string, unknown>): ContainerNetworkAttachment[] {
  const settings = asRecord(inspect.NetworkSettings) ?? asRecord(inspect.networkSettings)
  const networks = asRecord(settings?.Networks) ?? asRecord(settings?.networks)
  if (!networks) return []
  return Object.entries(networks)
    .map(([name, raw]) => {
      const row = asRecord(raw) ?? {}
      const prefix = field(row, 'IPPrefixLen', 'ipPrefixLen')
      return {
        name,
        networkId: field(row, 'NetworkID', 'NetworkId', 'networkId'),
        ipAddress: field(row, 'IPAddress', 'ipAddress'),
        ipPrefixLen: prefix && prefix !== '0' ? prefix : '',
        gateway: field(row, 'Gateway', 'gateway'),
        aliases: parseAliases(row.Aliases ?? row.aliases),
        macAddress: field(row, 'MacAddress', 'macAddress'),
      }
    })
    .sort((a, b) => a.name.localeCompare(b.name))
}

/**
 * Reads the network mode from a container inspect payload.
 *
 * @param {Record<string, unknown>} inspect - `docker inspect` object for a container.
 * @returns {string} Network mode such as `bridge`, `host` or `container:<id>`.
 */
export function parseNetworkMode(inspect: Record<string, unknown>): string {
  const hostConfig = asRecord(inspect.HostConfig) ?? asRecord(inspect.hostConfig)
  return field(hostConfig ?? {}, 'NetworkMode', 'networkMode')
}

/**
 * Reads every container currently attached to a network inspect payload.
 *
 * @param {Record<string, unknown>} inspect - `docker network inspect` object.
 * @returns {NetworkMember[]} Members sorted by container name.
 */
export function parseNetworkMembers(inspect: Record<string, unknown>): NetworkMember[] {
  const containers = asRecord(inspect.Containers) ?? asRecord(inspect.containers)
  if (!containers) return []
  return Object.entries(containers)
    .map(([id, raw]) => {
      const row = asRecord(raw) ?? {}
      return {
        id,
        name: field(row, 'Name', 'name').replace(/^\//, ''),
        ipv4: field(row, 'IPv4Address', 'ipv4Address'),
        ipv6: field(row, 'IPv6Address', 'ipv6Address'),
        macAddress: field(row, 'MacAddress', 'macAddress'),
      }
    })
    .sort((a, b) => (a.name || a.id).localeCompare(b.name || b.id))
}

/**
 * Reads a display IPAM subnet from a network inspect payload.
 *
 * @param {Record<string, unknown>} inspect - `docker network inspect` object.
 * @returns {string} First IPv4 subnet, or an empty string when unavailable.
 */
export function parseNetworkSubnet(inspect: Record<string, unknown>): string {
  const ipam = asRecord(inspect.IPAM) ?? asRecord(inspect.ipam)
  const config = ipam?.Config ?? ipam?.config
  if (!Array.isArray(config)) return ''
  for (const item of config) {
    const row = asRecord(item)
    const subnet = row ? field(row, 'Subnet', 'subnet') : ''
    if (subnet && !subnet.includes(':')) return subnet
  }
  const first = asRecord(config[0])
  return first ? field(first, 'Subnet', 'subnet') : ''
}
