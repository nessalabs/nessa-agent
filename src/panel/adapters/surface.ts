import * as React from "react"

import { type Surface } from "../model"

export type { Surface }

const storageKey = "nessa.surface"

function read(): Surface {
  try {
    return window.localStorage.getItem(storageKey) === "clear" ? "clear" : "translucent"
  } catch {
    return "translucent"
  }
}

export function useSurface(): [Surface, () => void] {
  const [surface, setSurface] = React.useState<Surface>(read)

  const toggle = React.useCallback(() => {
    setSurface((current) => {
      const next = current === "translucent" ? "clear" : "translucent"
      try {
        window.localStorage.setItem(storageKey, next)
      } catch (ignored) {
        void ignored
      }
      return next
    })
  }, [])

  return [surface, toggle]
}
