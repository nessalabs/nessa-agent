import { useEffect, useRef } from "react"
import { settingsHeadingId } from "./settings-controls"

export function focusIsLost(): boolean {
  const active = document.activeElement
  return active === null || active === document.body
}

export function usePageFocus(
  page: string,
  openerOf: (left: string) => string | undefined,
) {
  const shown = useRef(page)
  const openerRef = useRef(openerOf)
  openerRef.current = openerOf
  useEffect(() => {
    const left = shown.current
    if (left === page) return
    shown.current = page
    queueMicrotask(() => {
      if (shown.current !== page || !focusIsLost()) return
      const selector = openerRef.current(left)
      const opener = selector ? document.querySelector<HTMLElement>(selector) : null
      if (opener) {
        opener.focus()
        return
      }
      const heading = document.getElementById(settingsHeadingId)
      if (!heading) return
      heading.tabIndex = -1
      heading.focus({ preventScroll: true })
    })
  }, [page])
}
