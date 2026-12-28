import type { ArtifactAsk } from "./artifacts"
import type { ModelRef, SessionSummary } from "./workspace-index"
import { titleFrom } from "./transcript"

export type ChatFate = "kept" | "deleted" | "missing"

export interface Draft {
  readonly id: string
  readonly channelId: string
  readonly model?: ModelRef
  readonly about?: ArtifactAsk
}

export function keepShownDrafts(
  drafts: Readonly<Record<string, Draft>>,
  kept: ReadonlySet<string>,
): Readonly<Record<string, Draft>> {
  const ids = Object.keys(drafts)
  if (ids.every((id) => kept.has(id))) return drafts
  return Object.fromEntries(
    ids.filter((id) => kept.has(id)).map((id) => [id, drafts[id]]),
  )
}

export function startSession(
  draft: Draft,
  model: ModelRef,
  text: string,
  at: number,
): SessionSummary {
  return {
    id: draft.id,
    channelId: draft.channelId,
    title: titleFrom(text),
    model,
    status: "running",
    startedAt: at,
    updatedAt: at,
    preview: text,
    pinned: false,
    unread: false,
    revision: 0,
  }
}
