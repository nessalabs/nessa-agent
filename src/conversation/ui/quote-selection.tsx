import { lazy, Suspense, useState, type RefObject } from "react"
import type { QuotedPassage } from "../model"
import { QuotePillBoundary } from "./quote-pill-boundary"
import { useQuotedWords, type QuoteRefusal } from "./use-quoted-words"

export const loadReplyPill = () => import("./reply-pill")

const HALF_WIDTH = 152

export function QuoteSelection({
  surface,
  onReply,
  load = loadReplyPill,
}: {
  surface: RefObject<HTMLElement | null>
  onReply: (passage: QuotedPassage) => QuoteRefusal | null
  load?: typeof loadReplyPill
}) {
  const words = useQuotedWords(surface, onReply, {
    resting: HALF_WIDTH,
    composing: HALF_WIDTH,
  })
  const [ReplyPill, setReplyPill] = useState(() => lazy(load))
  if (!words) return null
  return (
    <QuotePillBoundary
      place={words.place}
      onFailed={() => setReplyPill(() => lazy(load))}
      onDismiss={words.onDismiss}
    >
      <Suspense fallback={null}>
        <ReplyPill words={words} />
      </Suspense>
    </QuotePillBoundary>
  )
}
