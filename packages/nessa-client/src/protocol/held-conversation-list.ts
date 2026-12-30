import type {
  SessionsListFollowed,
  SessionLive,
  SessionRow,
  SessionsLive,
  SessionsShared,
  SessionSummary,
} from "../generated/product.js"

export type HeldSession = SessionSummary & Pick<SessionLive, "rings">

export interface HeldConversationList {
  take(step: {
    readonly start: boolean
    readonly changes: readonly SessionsListFollowed[]
  }): void
  rows(): readonly HeldSession[]
}

export function heldConversationList(): HeldConversationList {
  const own = new Map<string, SessionRow>()
  const liveParts = held<SessionsLive>()
  const sharedParts = held<SessionsShared>()
  let live = new Map<string, SessionLive>()
  let shared = new Map<string, SessionSummary>()

  const takeLive = (part: SessionsLive) => {
    const parts = liveParts.take(part)
    if (parts) live = byId(parts.flatMap(({ sessions: conversations }) => conversations))
  }
  const takeShared = (part: SessionsShared) => {
    const parts = sharedParts.take(part)
    if (!parts) return
    const told = byId(parts.flatMap(({ sessions: conversations }) => conversations))
    const complete = parts.every((one) => one.complete)
    shared = complete ? told : new Map([...shared, ...told])
  }
  return {
    take({ start, changes }) {
      if (start) {
        own.clear()
        liveParts.drop()
        sharedParts.drop()
      }
      for (const change of changes) {
        for (const row of change.rows ?? []) own.set(row.sessionId, row)
        if (change.removed !== undefined) own.delete(change.removed)
        if (change.live) takeLive(change.live)
        if (change.shared) takeShared(change.shared)
      }
    },
    rows() {
      const rows: HeldSession[] = [...own.values()].map((row) => ({
        ...row,
        ...(live.get(row.sessionId) ?? { running: false }),
      }))
      for (const row of shared.values()) if (!own.has(row.sessionId)) rows.push(row)
      return rows.sort(
        (left, right) =>
          right.updatedAtMs - left.updatedAtMs ||
          (left.sessionId < right.sessionId ? -1 : 1),
      )
    },
  }
}

function held<Part extends { readonly part: number; readonly of: number }>() {
  let parts = new Map<number, Part>()
  let of = 0
  return {
    take(part: Part): Part[] | undefined {
      if (part.of !== of) parts = new Map()
      of = part.of
      parts.set(part.part, part)
      return parts.size === of ? [...parts.values()] : undefined
    },
    drop() {
      parts = new Map()
      of = 0
    },
  }
}

const byId = <T extends { readonly sessionId: string }>(all: readonly T[]) =>
  new Map(all.map((one) => [one.sessionId, one]))
