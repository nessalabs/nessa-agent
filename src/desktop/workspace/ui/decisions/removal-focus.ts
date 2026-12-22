import { useLayoutEffect, useRef, type FocusEvent } from "react"

export interface RemovalFocus {
  readonly onFocus: () => void
  readonly onBlur: (event: FocusEvent<HTMLElement>) => void
}

export function useRemovalFocus(
  ids: readonly string[],
  restore: (at: number) => HTMLElement | null | undefined,
): (id: string) => RemovalFocus {
  const held = useRef<{ readonly id: string; readonly at: number }>(undefined)
  useLayoutEffect(() => {
    const was = held.current
    if (!was) return
    const at = ids.indexOf(was.id)
    if (at >= 0) {
      held.current = { id: was.id, at }
      return
    }
    const next = restore(was.at)
    if (next?.matches(":disabled")) return
    held.current = undefined
    const active = document.activeElement
    if (next && (!active || active.contains(next))) next.focus()
  })
  return (id) => ({
    onFocus: () => {
      held.current = { id, at: ids.indexOf(id) }
    },
    onBlur: (event) => {
      const to = event.relatedTarget
      if (to && !event.currentTarget.contains(to)) held.current = undefined
    },
  })
}

export function nearest(selector: string, at: number): HTMLElement | undefined {
  const found = document.querySelectorAll<HTMLElement>(selector)
  return found[at] ?? found[found.length - 1]
}
