import { lazy, Suspense, useState, type RefObject } from "react"
import { MessageSquare } from "lucide-react"
import type { QuotedPassage, QuotedSelectionRefusal } from "../model"
import { QuotePillBoundary } from "./quote-pill-boundary"
import { useQuotedWords } from "./use-quoted-words"

export const loadQuotePill = () => import("./quote-pill")

const COMPOSING_HALF_WIDTH = 132

export function QuoteSelection({
  surface,
  onQuote,
  load = loadQuotePill,
}: {
  surface: RefObject<HTMLElement | null>
  onQuote: (passage: QuotedPassage) => QuotedSelectionRefusal | null
  load?: typeof loadQuotePill
}) {
  const words = useQuotedWords(surface, onQuote, COMPOSING_HALF_WIDTH)
  const [QuotePill, setQuotePill] = useState(() => lazy(load))
  if (!words) return null
  return (
    <QuotePillBoundary
      place={words.place}
      onFailed={() => setQuotePill(() => lazy(load))}
      onDismiss={words.onDismiss}
    >
      <Suspense fallback={null}>
        <QuotePill words={words} icon={<MessageSquare aria-hidden="true" />} />
      </Suspense>
    </QuotePillBoundary>
  )
}
