import { lazy, Suspense, type RefObject } from "react"
import { MessageSquare } from "lucide-react"
import type { QuotedPassage, QuotedSelectionRefusal } from "../model"
import { useQuotedWords } from "./use-quoted-words"

export const loadQuotePill = () => import("./quote-pill")

const COMPOSING_HALF_WIDTH = 132

const QuotePill = lazy(loadQuotePill)

export function QuoteSelection({
  surface,
  onQuote,
}: {
  surface: RefObject<HTMLElement | null>
  onQuote: (passage: QuotedPassage) => QuotedSelectionRefusal | null
}) {
  const words = useQuotedWords(surface, onQuote, COMPOSING_HALF_WIDTH)
  if (!words) return null
  return (
    <Suspense fallback={null}>
      <QuotePill words={words} icon={<MessageSquare aria-hidden="true" />} />
    </Suspense>
  )
}
