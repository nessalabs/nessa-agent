import * as React from "react"

export function useAccessFocus({
  ask,
  isListDrawn,
  isComposerDrawn,
  focusComposer,
}: {
  ask: () => void
  isListDrawn: boolean
  isComposerDrawn: boolean
  focusComposer: () => void
}): { listRef: React.RefObject<HTMLElement | null>; askForAccess: () => void } {
  const listRef = React.useRef<HTMLElement>(null)
  const wasListDrawn = React.useRef(false)
  const wasComposerDrawn = React.useRef(false)
  React.useEffect(() => {
    if (
      wasListDrawn.current &&
      isComposerDrawn &&
      document.activeElement === document.body
    )
      focusComposer()
    if (
      wasComposerDrawn.current &&
      isListDrawn &&
      (document.activeElement === document.body ||
        document.activeElement?.checkVisibility() === false)
    )
      listRef.current?.focus()
    wasComposerDrawn.current = isComposerDrawn
    wasListDrawn.current = isListDrawn
  }, [isListDrawn, isComposerDrawn, focusComposer])
  return {
    listRef,
    askForAccess: () => {
      ask()
      requestAnimationFrame(() => listRef.current?.querySelector("button")?.focus())
    },
  }
}
