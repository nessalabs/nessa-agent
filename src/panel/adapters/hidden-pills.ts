import * as React from "react"

import { withHidden } from "../../conversation"

const storageKey = "nessa.pills.hidden"

export type PillStorage = Pick<Storage, "getItem" | "setItem">

function read(storage: PillStorage): readonly string[] {
  try {
    const kept: unknown = JSON.parse(storage.getItem(storageKey) ?? "[]")
    return Array.isArray(kept) ? kept.filter((mark) => typeof mark === "string") : []
  } catch {
    return []
  }
}

export function useHiddenPills(
  storage: PillStorage,
): [readonly string[], (mark: string) => void] {
  const [hidden, setHidden] = React.useState(() => read(storage))
  const hide = React.useCallback(
    (mark: string) => {
      const next = withHidden(read(storage), mark)
      setHidden((current) => withHidden(current, mark))
      try {
        storage.setItem(storageKey, JSON.stringify(next))
      } catch (error) {
        console.warn("A hidden pill will be back after Nessa is opened again", error)
      }
    },
    [storage],
  )
  return [hidden, hide]
}
