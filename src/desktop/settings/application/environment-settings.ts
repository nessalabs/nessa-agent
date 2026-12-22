import type { Environment } from "../model/environment-reach"
import {
  stepEnvironments,
  type EnvironmentEvent,
  type EnvironmentRecords,
  type EnvironmentRequest,
  type Values,
} from "../model/environment-values"

export interface EnvironmentSettings<V extends Values> {
  read(id: string): Promise<V>
  change(id: string, patch: Partial<V>): Promise<V>
}

export interface EnvironmentList {
  list(): readonly Environment[]
  subscribe(listener: () => void): () => void
}

export interface EnvironmentValues<V extends Values> {
  records(): EnvironmentRecords<V>
  subscribe(listener: () => void): () => void
  change(
    ids: readonly string[],
    patch: Partial<V>,
    onAnswered?: () => void,
  ): Promise<boolean>
  readAgain(): void
  close(): void
}

type Outcome = "kept" | "missed" | "pending"

function outcomeOf<V extends Values>(
  records: EnvironmentRecords<V>,
  id: string,
  patch: Partial<V>,
): Outcome {
  const record = records.get(id)
  if (!record) return "missed"
  const touches = (part: Partial<V> | undefined) =>
    part !== undefined && Object.keys(patch).some((key) => Object.hasOwn(part, key))
  if (touches(record.flight) || touches(record.waiting)) return "pending"
  return touches(record.missed) ? "missed" : "kept"
}

export function createEnvironmentValues<V extends Values>({
  settings,
  environments,
}: {
  readonly settings: EnvironmentSettings<V>
  readonly environments: EnvironmentList
}): EnvironmentValues<V> {
  let records: EnvironmentRecords<V> = new Map()
  const listeners = new Set<() => void>()

  let issued = 0

  const ask = (request: EnvironmentRequest<V>) => {
    const { id, token } = request
    issued = Math.max(issued, token)
    const answer =
      request.kind === "read" ? settings.read(id) : settings.change(id, request.patch)
    answer.then(
      (value) => take({ kind: "answered", id, token, value }),
      () => take({ kind: "failed", id, token }),
    )
  }
  const take = (event: EnvironmentEvent<V>) => {
    const step = stepEnvironments(records, event)
    records = step.records
    for (const request of step.requests) ask(request)
    for (const listener of [...listeners]) listener()
  }
  const relist = () => take({ kind: "listed", environments: environments.list(), issued })
  const stopListing = environments.subscribe(relist)
  relist()

  return {
    records: () => records,
    subscribe(listener) {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
    change(ids, patch, onAnswered) {
      return new Promise((resolve) => {
        let waiting = ids
        const look = () => {
          const outcomes = ids.map((id) => outcomeOf(records, id, patch))
          const still = ids.filter((_, at) => outcomes[at] === "pending")
          if (still.length < waiting.length) onAnswered?.()
          waiting = still
          if (still.length === 0) listeners.delete(look)
          if (outcomes.includes("kept")) resolve(true)
          else if (still.length === 0) resolve(false)
        }
        take({ kind: "changed", ids, patch })
        listeners.add(look)
        look()
      })
    },
    readAgain: () => take({ kind: "read-again" }),
    close: stopListing,
  }
}

export function keptOnce<T>(make: () => T): () => T {
  let kept: { readonly value: T } | undefined
  return () => (kept ??= { value: make() }).value
}
