import * as React from "react"

import { onWindowResize, windowSize, type PanelSize } from "../../host"

export function usePanelFrame() {
  React.useEffect(() => {
    let stale = false
    const publish = (size: PanelSize | null) => {
      if (!stale) publishWindowSize(size)
    }

    void windowSize().then(publish, (error) => {
      console.error("[nessa] could not read the panel's size", error)
    })
    const subscription = onWindowResize(publish)

    return () => {
      stale = true
      void subscription.then((unlisten) => unlisten())
    }
  }, [])
}

export function publishWindowSize(size: PanelSize | null) {
  if (!size) return
  if (!Number.isFinite(size.width) || !Number.isFinite(size.height)) return
  if (size.width <= 0 || size.height <= 0) return
  const root = document.documentElement
  root.style.setProperty("--nessa-window-width", `${size.width}px`)
  root.style.setProperty("--nessa-window-height", `${size.height}px`)
}
