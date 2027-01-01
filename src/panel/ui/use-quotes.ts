import * as React from "react"
import {
  contentQuotes,
  quoteContent,
  quotedCommentFits,
  textContent,
  type AskedDecision,
  type QuotedPassage,
  type useConversation,
} from "../../conversation"

type Viewed =
  | { conversationId: string; quoteId: string }
  | { conversationId: string; passage: QuotedPassage }

export function useQuotes(
  chat: ReturnType<typeof useConversation>,
  focusComposer: () => void,
  asked: AskedDecision | undefined,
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

  const sayRef = React.useRef(chat.sayBesideDraft)
  sayRef.current = chat.sayBesideDraft
  const askedRef = React.useRef(asked)
  askedRef.current = asked
  const reply = React.useCallback(
    ({ quote, comment }: QuotedPassage) => {
      const isTaken = sayRef.current(
        [...quoteContent([{ quote, comment: "" }]), ...textContent(comment)],
        askedRef.current,
      )
      if (!isTaken) return "not-sent"
      focusComposer()
      return null
    },
    [focusComposer],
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
    reply,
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
