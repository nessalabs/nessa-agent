import { Suspense, type RefObject } from "react"
import { useQuotedWords } from "../../../../conversation"
import { lazySurface, SurfaceBoundary } from "../../../lazy/lazy-surface"
import { addComposerQuote } from "../../adapters/store/commands"
import { useWorkspaceDispatch } from "../../adapters/store/hooks"

const HALF_WIDTH = { resting: 67, composing: 162 }

export const quoteSelectionPillSurface = lazySurface(
  "Quote selection",
  () => import("./quote-selection-pill"),
)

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
    HALF_WIDTH,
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
