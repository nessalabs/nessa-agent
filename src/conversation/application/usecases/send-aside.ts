import {
  contentText,
  conversation,
  type Conversation,
  type ConversationSelection,
  type FileAttachment,
  type MessageContent,
} from "../../model"
import {
  findConversation,
  replaceConversation,
  takeConversationId,
  takePlacementId,
} from "../internal"
import type { LocalTabs } from "../local-tabs"
import { declineReason, draftMessage, type DraftDecline } from "./send-draft"

const SETTLED_IN_THE_NEW_CHAT = new Set(["upload-in-flight", "image-input-unknown"])

export function declineAside(
  from: Conversation,
  input: { content: MessageContent; connected: boolean },
  canChoosePaths: boolean,
): DraftDecline | null {
  const decline = declineReason(
    { ...conversation(from.id), draft: from.draft, remote: from.remote },
    input,
    canChoosePaths,
  )
  return decline && SETTLED_IN_THE_NEW_CHAT.has(decline.kind) ? null : decline
}

export function moveDraftAside(
  tabs: LocalTabs,
  input: { id: string; content: MessageContent; selection?: ConversationSelection },
): LocalTabs {
  const from = findConversation(tabs, input.id)
  if (!from) return tabs
  let next = takeConversationId(tabs)
  const beside = next.id
  const draft = draftMessage(from, input.content).map((part) => {
    if (part.type !== "file") return part
    const placed = takePlacementId(next.tabs)
    next = { ...next, tabs: placed.tabs }
    return {
      ...part,
      placementId: placed.id,
      upload: { status: "not-started" },
    } satisfies FileAttachment
  })
  const emptied = replaceConversation(next.tabs, {
    ...from,
    draft: [],
    draftReset: (from.draftReset ?? 0) + 1,
    draftTurn: undefined,
    ...(from.errorTurn === undefined ? { error: undefined, failure: undefined } : {}),
  })
  return {
    ...emptied,
    conversations: [
      ...emptied.conversations,
      {
        ...conversation(beside),
        selection: input.selection,
        draft,
        sendsWhenReady: true,
      },
    ],
  }
}

export function takeAside(tabs: LocalTabs, id: string): LocalTabs {
  const item = findConversation(tabs, id)
  if (!item?.sendsWhenReady) return tabs
  return replaceConversation(tabs, { ...item, sendsWhenReady: undefined })
}

export function changesAside(item: Conversation, draft: MessageContent): boolean {
  return item.sendsWhenReady === true && contentText(draft) !== contentText(item.draft)
}
