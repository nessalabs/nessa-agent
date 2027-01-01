import * as React from "react"

import { withHidden } from "../../conversation"

const storageKey = "nessa.pills.hidden"

export type OpenPillStorage = () => Pick<Storage, "getItem" | "setItem">

function read(openStorage: OpenPillStorage): readonly string[] {
  try {
    const kept: unknown = JSON.parse(openStorage().getItem(storageKey) ?? "[]")
    return Array.isArray(kept) ? kept.filter((mark) => typeof mark === "string") : []
  } catch {
    return []
  }
}

export function useHiddenPills(
  openStorage: OpenPillStorage,
): [readonly string[], (mark: string) => void] {
  const [hidden, setHidden] = React.useState(() => read(openStorage))
  const hide = React.useCallback(
    (mark: string) => {
      const next = withHidden(read(openStorage), mark)
      setHidden((current) => withHidden(current, mark))
      try {
        openStorage().setItem(storageKey, JSON.stringify(next))
      } catch (error) {
        console.warn("A hidden pill will be back after Nessa is opened again", error)
      }
    },
    [openStorage],
  )
  return [hidden, hide]
}
