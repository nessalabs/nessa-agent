import type { ConversationTranscriptState } from "./types"

export interface HistoryExtent {
  readonly omitted: boolean
  readonly unconfirmed: boolean
  readonly earlier?: boolean
}

export interface HistoryNotice {
  readonly kind: "omitted" | "unconfirmed"
  readonly text: string
}

export const omittedHistoryNotice = "Some conversation content is not shown."

export const unconfirmedHistoryNotice =
  "Conversation history is not confirmed. Recent activity may be missing."

const historyConfirmed: { readonly [K in ConversationTranscriptState]: boolean } = {
  not_loaded: false,
  partial: false,
  complete_empty: true,
  complete: true,
  stale: false,
  unknown: false,
}

export function historyExtent(
  view:
    | {
        readonly truncated: boolean
        readonly earlier?: boolean
        readonly transcriptState: ConversationTranscriptState
      }
    | undefined,
): HistoryExtent | undefined {
  if (!view) return undefined
  const omitted = view.truncated
  const unconfirmed = !historyConfirmed[view.transcriptState]
  const earlier = view.earlier === true
  if (!omitted && !unconfirmed && !earlier) return undefined
  return earlier ? { omitted, unconfirmed, earlier } : { omitted, unconfirmed }
}

export function historyNotices(
  history: HistoryExtent | undefined,
  { pagesEarlier = false }: { readonly pagesEarlier?: boolean } = {},
): readonly HistoryNotice[] {
  if (!history) return []
  return [
    ...(history.omitted || (history.earlier === true && !pagesEarlier)
      ? [{ kind: "omitted" as const, text: omittedHistoryNotice }]
      : []),
    ...(history.unconfirmed
      ? [{ kind: "unconfirmed" as const, text: unconfirmedHistoryNotice }]
      : []),
  ]
}
