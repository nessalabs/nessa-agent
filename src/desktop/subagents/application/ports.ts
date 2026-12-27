import { decodeId, encodeId } from "../../model/id-encoding"
import type { Subagent } from "../model/subagent"

export interface SubagentFailure {
  readonly kind: "unavailable"
}

export type SubagentRead =
  | { readonly kind: "unread" }
  | {
      readonly kind: "ready"
      readonly subagents: readonly Subagent[]
      readonly unreadable: readonly string[]
    }
  | { readonly kind: "failed"; readonly failure: SubagentFailure }

export interface SubagentSource {
  forSession(sessionId: string): SubagentRead
  subscribe(listener: () => void): () => void
}

export interface SubagentLog {
  warn(message: string): void
}

export const subagentsPluginId = "subagents"

export const sampleSubagentKey = "sample"

export function joinedSubagentId(sourceKey: string, sourceId: string): string {
  return `${encodeId(sourceKey)}:${encodeId(sourceId)}`
}

export function splitJoinedSubagentId(
  joined: string,
): { readonly sourceKey: string; readonly sourceId: string } | null {
  const colon = joined.indexOf(":")
  if (colon < 0) return null
  const sourceKey = decodeId(joined.slice(0, colon))
  const sourceId = decodeId(joined.slice(colon + 1))
  if (sourceKey === null || sourceId === null) return null
  return { sourceKey, sourceId }
}

export class RepeatedSubagentSourceKey extends Error {
  readonly key: string

  constructor(key: string) {
    super(`A subagent source key is repeated: ${key}`)
    this.name = "RepeatedSubagentSourceKey"
    this.key = key
  }
}

const unavailable: SubagentFailure = { kind: "unavailable" }

interface Part {
  readonly key: string
  readonly source: SubagentSource
}

export function joinSubagentSources(
  parts: readonly Part[],
  log: SubagentLog,
): SubagentSource {
  const seen = new Set<string>()
  for (const part of parts) {
    if (seen.has(part.key)) throw new RepeatedSubagentSourceKey(part.key)
    seen.add(part.key)
  }

  const generation = new Map<string, number>()
  const combined = new Map<
    string,
    { readonly stamp: string; readonly read: SubagentRead }
  >()
  const listeners = new Set<() => void>()

  for (const part of parts) {
    part.source.subscribe(() => {
      generation.set(part.key, (generation.get(part.key) ?? 0) + 1)
      combined.clear()
      for (const listener of listeners) listener()
    })
  }

  const stamp = () =>
    parts.map((part) => String(generation.get(part.key) ?? 0)).join("\0")

  return {
    forSession(sessionId) {
      const now = stamp()
      const hit = combined.get(sessionId)
      if (hit && hit.stamp === now) return hit.read
      const read = combine(
        parts.map((part) => ({
          key: part.key,
          read: admit(part.key, sessionId, part.source.forSession(sessionId), log),
        })),
      )
      combined.set(sessionId, { stamp: now, read })
      return read
    },
    subscribe(listener) {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
  }
}

export function unreadSubagentSource(): SubagentSource {
  const unread: SubagentRead = { kind: "unread" }
  return {
    forSession() {
      return unread
    },
    subscribe() {
      return () => {}
    },
  }
}

function admit(
  key: string,
  sessionId: string,
  read: SubagentRead,
  log: SubagentLog,
): SubagentRead {
  if (read.kind !== "ready") return read
  const seen = new Set<string>()
  const subagents: Subagent[] = []
  let dropped = false
  for (const subagent of read.subagents) {
    if (seen.has(subagent.id)) {
      dropped = true
      continue
    }
    seen.add(subagent.id)
    subagents.push({ ...subagent, id: joinedSubagentId(key, subagent.id) })
  }
  if (dropped) log.warn(`subagents: source "${key}" repeated an id for "${sessionId}"`)
  return { kind: "ready", subagents, unreadable: read.unreadable }
}

function combine(
  reads: readonly { readonly key: string; readonly read: SubagentRead }[],
): SubagentRead {
  let waiting = false
  let ready = 0
  const subagents: Subagent[] = []
  const unreadable: string[] = []
  for (const part of reads) {
    if (part.read.kind === "unread") waiting = true
    else if (part.read.kind === "failed") pushKey(unreadable, part.key)
    else {
      ready += 1
      subagents.push(...part.read.subagents)
      for (const key of part.read.unreadable) pushKey(unreadable, key)
    }
  }
  if (waiting) return { kind: "unread" }
  if (ready === 0 && unreadable.length > 0)
    return { kind: "failed", failure: unavailable }
  return { kind: "ready", subagents, unreadable }
}

function pushKey(keys: string[], key: string) {
  if (!keys.includes(key)) keys.push(key)
}
