import {
  contentQuotes,
  quotedComment,
  quotedPassageOf,
  quotedSelectionRefusal,
  type Conversation,
  type MessageContent,
  type QuotedSelectionRefusal,
} from "../../model"
import {
  findConversation,
  replaceConversation,
  takePlacementId,
  withDraft,
} from "../internal"
import type { LocalTabs } from "../local-tabs"

export function quoteRefusal(
  current: Conversation,
  offered: { quote: string; comment: string },
): QuotedSelectionRefusal | null {
  return quotedSelectionRefusal(
    contentQuotes(current.draft),
    quotedPassageOf(offered.quote, offered.comment),
  )
}

export function addQuote(
  tabs: LocalTabs,
  input: { id: string; quote: string; comment: string },
): LocalTabs {
  const current = findConversation(tabs, input.id)
  const passage = quotedPassageOf(input.quote, input.comment)
  if (!current || !passage || quoteRefusal(current, input)) return tabs
  const placed = takePlacementId(tabs)
  return replaceConversation(
    placed.tabs,
    changed(current, [...current.draft, { type: "quote", id: placed.id, ...passage }]),
  )
}

export function commentOnQuote(
  tabs: LocalTabs,
  input: { id: string; quoteId: string; comment: string },
): LocalTabs {
  const current = findConversation(tabs, input.id)
  const held = current ? contentQuotes(current.draft) : []
  if (!current || !held.some((quote) => quote.id === input.quoteId)) return tabs
  const comment = quotedComment(held, input.quoteId, input.comment)
  return replaceConversation(
    tabs,
    changed(
      current,
      current.draft.map((part) =>
        part.type === "quote" && part.id === input.quoteId ? { ...part, comment } : part,
      ),
    ),
  )
}

export function removeQuote(
  tabs: LocalTabs,
  input: { id: string; quoteId: string },
): LocalTabs {
  const current = findConversation(tabs, input.id)
  if (!current) return tabs
  return replaceConversation(
    tabs,
    changed(
      current,
      current.draft.filter((part) => part.type !== "quote" || part.id !== input.quoteId),
    ),
  )
}

function changed(current: Conversation, draft: MessageContent): Conversation {
  return withDraft({ ...current, sendsWhenReady: undefined }, draft)
}
