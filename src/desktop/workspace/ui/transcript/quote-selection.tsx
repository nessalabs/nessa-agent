import { Suspense, type RefObject } from "react"
import { loadQuotePill, useQuotedWords, type QuotedWords } from "../../../../conversation"
import { lazySurface, SurfaceBoundary } from "../../../lazy/lazy-surface"
import { addComposerQuote } from "../../adapters/store/commands"
import { useWorkspaceDispatch } from "../../adapters/store/hooks"

const COMPOSING_WITH_MICROPHONE_HALF_WIDTH = 162

export const quoteSelectionPillSurface = lazySurface("Quote selection", async () => {
  const [{ default: Selection }, { default: Pill }] = await Promise.all([
    import("./quote-selection-pill"),
    loadQuotePill(),
  ])
  return {
    default: ({ words }: { words: QuotedWords }) => (
      <Selection words={words} Pill={Pill} />
    ),
  }
})

export function QuoteSelection({
  sessionId,
  surface,
}: {
  sessionId: string
  surface: RefObject<HTMLElement | null>
}) {
  const dispatch = useWorkspaceDispatch()
  const words = useQuotedWords(
    surface,
    (passage) => dispatch(addComposerQuote({ sessionId, ...passage })),
    COMPOSING_WITH_MICROPHONE_HALF_WIDTH,
  )
  if (!words) return null
  return (
    <SurfaceBoundary place="overlay" onClose={words.onDismiss}>
      <Suspense fallback={null}>
        <quoteSelectionPillSurface.Surface words={words} />
      </Suspense>
    </SurfaceBoundary>
  )
}
