import * as React from "react"

import { withHidden } from "../../conversation"

const storageKey = "nessa.pills.hidden"

function read(): readonly string[] {
  try {
    const kept: unknown = JSON.parse(window.localStorage.getItem(storageKey) ?? "[]")
    return Array.isArray(kept) ? kept.filter((mark) => typeof mark === "string") : []
  } catch {
    return []
  }
}

export function useHiddenPills(): [readonly string[], (mark: string) => void] {
  const [hidden, setHidden] = React.useState(read)
  const hide = React.useCallback((mark: string) => {
    const next = withHidden(read(), mark)
    setHidden((current) => withHidden(current, mark))
    try {
      window.localStorage.setItem(storageKey, JSON.stringify(next))
    } catch (error) {
      console.warn("A hidden pill will be back after Nessa is opened again", error)
    }
  }, [])
  return [hidden, hide]
}
