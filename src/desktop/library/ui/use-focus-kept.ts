import { useLayoutEffect, useRef, type FocusEvent } from "react"

interface Held {
  readonly key: string
  readonly at: number
  readonly page: Element | null
}

const beside = [
  "[data-library-results] button",
  ".library-crumb-back",
  "[data-library-add]",
  ".library-search input",
]

const outOfList = (active: Element | null) =>
  active === null || active.tagName === "BODY" || active.closest('[role="menu"]') !== null

export function focusBeside(page: Element | null | undefined) {
  beside
    .flatMap((each) => [...(page?.querySelectorAll<HTMLElement>(each) ?? [])])
    .find((each) => each.getClientRects().length > 0)
    ?.focus()
}

export function useFocusKept(keys: readonly string[]) {
  const list = useRef<HTMLUListElement>(null)
  const last = useRef<Held | null>(null)
  useLayoutEffect(() => {
    const held = last.current
    if (held === null || keys.includes(held.key)) return
    last.current = null
    if (!outOfList(document.activeElement)) return
    const items = list.current?.children ?? []
    const next = items[Math.min(held.at, items.length - 1)]
    const button = next?.querySelector<HTMLElement>("button")
    if (button) button.focus()
    else focusBeside(held.page)
  }, [keys])
  return {
    ref: list,
    onFocus: ({ target, currentTarget }: FocusEvent<HTMLUListElement>) => {
      const at = [...currentTarget.children].findIndex((each) => each.contains(target))
      const key = keys[at]
      if (key !== undefined)
        last.current = { key, at, page: currentTarget.closest(".library-page") }
    },
    onBlur: ({ target }: FocusEvent<HTMLUListElement>) =>
      queueMicrotask(() => {
        const active = document.activeElement
        if (!target.isConnected || outOfList(active)) return
        if (!list.current?.contains(active)) last.current = null
      }),
  }
}
