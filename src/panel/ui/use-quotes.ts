import * as React from "react"
import {
  contentQuotes,
  quotedCommentFits,
  type QuotedPassage,
  type useConversation,
} from "../../conversation"

type Viewed =
  | { conversationId: string; quoteId: string }
  | { conversationId: string; passage: QuotedPassage }

export function useQuotes(
  chat: ReturnType<typeof useConversation>,
  focusComposer: () => void,
) {
  const [viewed, setViewed] = React.useState<Viewed | null>(null)
  const active = chat.active.id
  const quotes = contentQuotes(chat.active.draft)
  const here = viewed?.conversationId === active ? viewed : null
  const quote =
    here && "quoteId" in here
      ? quotes.find((item) => item.id === here.quoteId)
      : undefined
  const passage = here && "passage" in here ? here.passage : quote

  const wordsRef = React.useRef(chat.quoteWords)
  wordsRef.current = chat.quoteWords
  const add = React.useCallback(
    (words: QuotedPassage) => {
      const refusal = wordsRef.current(active, words)
      if (refusal === null) focusComposer()
      return refusal
    },
    [active, focusComposer],
  )
  const openSent = React.useCallback(
    (sent: QuotedPassage) => setViewed({ conversationId: active, passage: sent }),
    [active],
  )
  const close = React.useCallback(() => setViewed(null), [])
  const remove = (quoteId: string) => {
    chat.removeQuote(active, quoteId)
    focusComposer()
  }
  return {
    quotes,
    passage,
    add,
    openSent,
    open: (quoteId: string) => setViewed({ conversationId: active, quoteId }),
    close,
    remove,
    comment: quote
      ? (words: string) => {
          if (!quotedCommentFits(quotes, quote.id, words)) return false
          chat.commentOnQuote(active, quote.id, words)
          return true
        }
      : undefined,
    removeViewed: quote ? () => remove(quote.id) : undefined,
  }
}
