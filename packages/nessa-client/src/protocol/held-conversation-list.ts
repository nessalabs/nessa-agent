import type {
  ConversationListFollowed,
  ConversationLive,
  ConversationRow,
  ConversationsLive,
  ConversationsShared,
  ConversationSummary,
} from "../generated/product.js"

export interface HeldConversationList {
  take(step: {
    readonly start: boolean
    readonly changes: readonly ConversationListFollowed[]
  }): void
  rows(): readonly ConversationSummary[]
}

export function heldConversationList(): HeldConversationList {
  const own = new Map<string, ConversationRow>()
  const liveParts = held<ConversationsLive>()
  const sharedParts = held<ConversationsShared>()
  let live = new Map<string, ConversationLive>()
  let shared = new Map<string, ConversationSummary>()

  const takeLive = (part: ConversationsLive) => {
    const parts = liveParts.take(part)
    if (parts) live = byId(parts.flatMap(({ conversations }) => conversations))
  }
  const takeShared = (part: ConversationsShared) => {
    const parts = sharedParts.take(part)
    if (!parts) return
    const told = byId(parts.flatMap(({ conversations }) => conversations))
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
        for (const row of change.rows ?? []) own.set(row.conversationId, row)
        if (change.removed !== undefined) own.delete(change.removed)
        if (change.live) takeLive(change.live)
        if (change.shared) takeShared(change.shared)
      }
    },
    rows() {
      const rows: ConversationSummary[] = [...own.values()].map((row) => ({
        ...row,
        ...(live.get(row.conversationId) ?? { running: false }),
      }))
      for (const row of shared.values()) if (!own.has(row.conversationId)) rows.push(row)
      return rows.sort(
        (left, right) =>
          right.updatedAtMs - left.updatedAtMs ||
          (left.conversationId < right.conversationId ? -1 : 1),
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

const byId = <T extends { readonly conversationId: string }>(all: readonly T[]) =>
  new Map(all.map((one) => [one.conversationId, one]))
