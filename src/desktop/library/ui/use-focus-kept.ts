import { useLayoutEffect, useRef, type FocusEvent } from "react"

const outOfList = (active: Element | null) =>
  active === null || active.tagName === "BODY" || active.closest('[role="menu"]') !== null

export function useFocusKept(keys: readonly string[]) {
  const list = useRef<HTMLUListElement>(null)
  const last = useRef<{ readonly key: string; readonly at: number } | null>(null)
  useLayoutEffect(() => {
    const held = last.current
    if (held === null || keys.includes(held.key)) return
    last.current = null
    const items = list.current?.children
    if (!items || !outOfList(document.activeElement)) return
    items[Math.min(held.at, items.length - 1)]
      ?.querySelector<HTMLElement>("button")
      ?.focus()
  }, [keys])
  return {
    ref: list,
    onFocus: ({ target, currentTarget }: FocusEvent<HTMLUListElement>) => {
      const at = [...currentTarget.children].findIndex((each) => each.contains(target))
      const key = keys[at]
      if (key !== undefined) last.current = { key, at }
    },
    onBlur: ({ target }: FocusEvent<HTMLUListElement>) =>
      queueMicrotask(() => {
        const active = document.activeElement
        if (!target.isConnected || outOfList(active)) return
        if (!list.current?.contains(active)) last.current = null
      }),
  }
}
