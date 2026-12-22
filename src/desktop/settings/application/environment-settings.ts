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
  change(ids: readonly string[], patch: Partial<V>): Promise<boolean>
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
  onAnswered,
}: {
  readonly settings: EnvironmentSettings<V>
  readonly environments: EnvironmentList
  readonly onAnswered?: () => void
}): EnvironmentValues<V> {
  let records: EnvironmentRecords<V> = new Map()
  const listeners = new Set<() => void>()

  const ask = (request: EnvironmentRequest<V>) => {
    const { id, token } = request
    const answer =
      request.kind === "read" ? settings.read(id) : settings.change(id, request.patch)
    answer.then(
      (value) => {
        take({ kind: "answered", id, token, value })
        if (request.kind === "change") onAnswered?.()
      },
      () => {
        take({ kind: "failed", id, token })
        if (request.kind === "change") onAnswered?.()
      },
    )
  }
  const take = (event: EnvironmentEvent<V>) => {
    const step = stepEnvironments(records, event)
    records = step.records
    for (const request of step.requests) ask(request)
    for (const listener of [...listeners]) listener()
  }
  const relist = () => take({ kind: "listed", environments: environments.list() })
  const stopListing = environments.subscribe(relist)
  relist()

  return {
    records: () => records,
    subscribe(listener) {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
    change(ids, patch) {
      return new Promise((resolve) => {
        const look = () => {
          const outcomes = ids.map((id) => outcomeOf(records, id, patch))
          const kept = outcomes.includes("kept")
          if (!kept && outcomes.includes("pending")) return
          listeners.delete(look)
          resolve(kept)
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
