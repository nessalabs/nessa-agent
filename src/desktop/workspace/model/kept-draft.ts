import type { AccessMode } from "./access"
import { isFileLost, type DraftImage } from "./draft-images"
import { parseQualifiedId, qualifyEntityId } from "./gateway-id"
import type { BaseChoice } from "./chat-base"
import type { QuotedSelection } from "../../../conversation"
import type { Draft } from "./session-lifecycle"
import type { TurnMessage } from "./transcript"
import type { ModelRef, SessionSummary } from "./workspace-index"

export interface JoinedDraft {
  readonly id: string
  readonly text: string
  readonly imageIds: readonly string[]
  readonly quoteIds: readonly string[]
}

export interface KeptDraft {
  readonly sessionId: string
  readonly messageId?: string
  readonly joined?: JoinedDraft
  readonly text: string
  readonly images: readonly DraftImage[]
  readonly quotes: readonly QuotedSelection[]
  readonly unsent: readonly TurnMessage[]
  readonly draft?: Draft
  readonly started?: SessionSummary
  readonly sideOf?: string
  readonly model?: ModelRef
  readonly access?: AccessMode
  readonly base?: BaseChoice
}

export type KeptDrafts = Readonly<Record<string, KeptDraft>>

export type KeptDraftChanges = ReadonlyMap<string, KeptDraft | null>

export function keptDraftChanges(
  written: ReadonlyMap<string, KeptDraft>,
  held: ReadonlyMap<string, KeptDraft>,
): KeptDraftChanges {
  const changes = new Map<string, KeptDraft | null>()
  for (const name of written.keys()) if (!held.has(name)) changes.set(name, null)
  for (const [name, draft] of held) {
    const before = written.get(name)
    if (!before || !sameKeptDraft(before, draft)) changes.set(name, draft)
  }
  return changes
}

export function keptDraftUnder(kept: KeptDraft, gatewayId: string): KeptDraft {
  if (parseQualifiedId(kept.sessionId).gatewayId === gatewayId) return kept
  const at = (id: string) => qualifyEntityId(gatewayId, parseQualifiedId(id).rawId)
  const { sessionId, sideOf, draft, started, base } = kept
  return {
    ...kept,
    sessionId: at(sessionId),
    ...(sideOf === undefined ? {} : { sideOf: at(sideOf) }),
    ...(base ? { base: { ...base, channelId: at(base.channelId) } } : {}),
    ...(draft
      ? { draft: { ...draft, id: at(draft.id), channelId: at(draft.channelId) } }
      : {}),
    ...(started
      ? {
          started: {
            ...started,
            id: at(started.id),
            channelId: at(started.channelId),
            ...(started.gatewayId === undefined ? {} : { gatewayId }),
          },
        }
      : {}),
  }
}

function sameKeptDraft(a: KeptDraft, b: KeptDraft): boolean {
  return (
    a.messageId === b.messageId &&
    a.joined === b.joined &&
    a.text === b.text &&
    a.images === b.images &&
    a.quotes === b.quotes &&
    a.unsent.length === b.unsent.length &&
    a.unsent.every((message, at) => message === b.unsent[at]) &&
    a.draft === b.draft &&
    a.started === b.started &&
    a.sideOf === b.sideOf &&
    a.model === b.model &&
    a.access === b.access &&
    a.base === b.base
  )
}

export const FILE_NOT_KEPT = "file_not_kept"
const SEND_UNCONFIRMED = "send_unconfirmed"

export const isUnconfirmed = ({ delivery }: TurnMessage): boolean =>
  delivery?.state === "failed" && delivery.diagnostic?.code === SEND_UNCONFIRMED

export function unconfirmed(message: TurnMessage): TurnMessage {
  const { attempt: _attempt, ...row } = message
  if (isFileLost(row.localImages))
    return {
      ...row,
      delivery: {
        state: "failed",
        reason: "unavailable",
        diagnostic: {
          code: FILE_NOT_KEPT,
          message: `This device had no room for ${(row.localImages ?? [])
            .filter((image) => image.lost)
            .map((image) => image.name)
            .join(", ")}. Dismiss puts the message back in the composer.`,
        },
      },
    }
  if (row.delivery?.state === "failed") return row
  return {
    ...row,
    delivery: {
      state: "failed",
      reason: "unavailable",
      ...(row.delivery?.model ? { model: row.delivery.model } : {}),
      diagnostic: {
        code: SEND_UNCONFIRMED,
        message: "This message was not confirmed. Sending it again cannot send it twice.",
      },
      ...(row.expectedAskId === undefined ? {} : { answerUnconfirmed: true as const }),
    },
  }
}
