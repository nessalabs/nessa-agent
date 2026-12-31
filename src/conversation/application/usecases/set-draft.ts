import { contentText, validDraftAttachments, type MessageContent } from "../../model"
import type { LocalTabs } from "../local-tabs"
import { findConversation, replaceConversation, withDraft } from "../internal"
import { changesAside } from "./send-aside"

const beside = (part: MessageContent[number]) =>
  part.type === "file" || part.type === "quote"

export function setDraft(
  tabs: LocalTabs,
  input: { draft: MessageContent; id?: string },
): LocalTabs {
  const current = findConversation(tabs, input.id ?? tabs.activeId)
  if (!current) return tabs
  const draft = [
    ...input.draft.filter((part) => part.type === "text" || part.type === "pasted-text"),
    ...current.draft.filter(beside),
  ]
  if (!validDraftAttachments(draft)) return tabs
  const next = withDraft(current, draft)
  return replaceConversation(
    tabs,
    changesAside(current, draft) ? { ...next, sendsWhenReady: undefined } : next,
  )
}

export function addWordsToDraft(
  tabs: LocalTabs,
  input: { words: string; id: string },
): LocalTabs {
  const current = findConversation(tabs, input.id)
  if (!current) return tabs
  const before = contentText(current.draft).trimEnd()
  const pasted = current.draft.filter((part) => part.type === "pasted-text")
  const together = [before, input.words].filter(Boolean).join("\n\n")
  const text = pasted.length > 0 ? together.slice(before.length) : together
  return replaceConversation(tabs, {
    ...current,
    draft: [
      ...(pasted.length > 0 ? current.draft.filter((part) => !beside(part)) : []),
      { type: "text", text },
      ...current.draft.filter(beside),
    ],
    draftReset: (current.draftReset ?? 0) + 1,
  })
}
