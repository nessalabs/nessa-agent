import type { AttachmentResource, Conversation, MessageContent } from "../../model"
import type { LocalTabs } from "../local-tabs"
import { attachmentResourceUsage } from "../queries/attachment-resources"
import { findConversation, replaceConversation, withDraft } from "../internal"

export function notUploaded(content: MessageContent): MessageContent {
  return content.map((part) =>
    part.type === "file" && part.upload.status === "stored"
      ? { ...part, upload: { status: "not-started" as const } }
      : part,
  )
}

export function forgetStoredUploads(tabs: LocalTabs, conversationId: string): LocalTabs {
  const current = findConversation(tabs, conversationId)
  if (!current) return tabs
  const draft = notUploaded(current.draft)
  if (draft.every((part, index) => part === current.draft[index])) return tabs
  return replaceConversation(tabs, withDraft(current, draft))
}

export function boundSentPreviews(tabs: LocalTabs, maxBytes: number): LocalTabs {
  const usage = attachmentResourceUsage(tabs)
  let held = [...usage.previews].reduce((sum, resource) => sum + resource.size, 0)
  if (held <= maxBytes) return tabs
  const evicted = new Set<AttachmentResource>()
  for (const resource of usage.previews) {
    if (held <= maxBytes) break
    evicted.add(resource)
    held -= resource.size
  }
  const conversations = tabs.conversations.map((conversation): Conversation => ({
    ...conversation,
    turns: conversation.turns.map((turn) => {
      if (turn.from !== "user") return turn
      return {
        ...turn,
        content: turn.content.map((part) =>
          part.type === "file" &&
          part.upload.status === "stored" &&
          evicted.has(part.resource)
            ? { type: "image-reference" as const, ...part.upload.image }
            : part,
        ),
      }
    }),
  }))
  return { ...tabs, conversations }
}
