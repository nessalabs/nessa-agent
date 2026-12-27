import { createContext, useContext, useLayoutEffect } from "react"
import type { Chord } from "../model/keyboard"
import {
  DEFAULT_ZOOM,
  parseZoom,
  zoomedIn,
  zoomedOut,
  type WindowZoom,
} from "../model/window-zoom"
import { useKeyBindings, type Binding } from "./key-bindings"
import { storedPreference } from "./stored-preference"

export interface WindowZoomHost {
  apply(zoom: WindowZoom): Promise<void>
}

const WindowZoomContext = createContext<WindowZoomHost | null>(null)

export const WindowZoomProvider = WindowZoomContext.Provider

const zoomPreference = storedPreference({
  key: "nessa.desktop.zoom",
  event: "nessa:desktop-zoom",
  parse: parseZoom,
})

export type ZoomCommand = "zoomIn" | "zoomOut" | "zoomReset"

const bind = (chord: Chord, command: ZoomCommand): Binding<ZoomCommand> => ({
  chord,
  command,
})

export const zoomShortcuts: readonly Binding<ZoomCommand>[] = [
  bind({ code: "Equal", command: true }, "zoomIn"),
  bind({ code: "Equal", command: true, shift: true }, "zoomIn"),
  bind({ code: "NumpadAdd", command: true }, "zoomIn"),
  bind({ code: "Minus", command: true }, "zoomOut"),
  bind({ code: "NumpadSubtract", command: true }, "zoomOut"),
  bind({ code: "Digit0", command: true }, "zoomReset"),
  bind({ code: "Numpad0", command: true }, "zoomReset"),
]

export function useZoomAvailable(): boolean {
  return useContext(WindowZoomContext) !== null
}

export const zoomNames: Readonly<Record<ZoomCommand, string>> = {
  zoomIn: "Zoom in",
  zoomOut: "Zoom out",
  zoomReset: "Actual size",
}

const steps: Readonly<Record<ZoomCommand, (zoom: WindowZoom) => WindowZoom>> = {
  zoomIn: zoomedIn,
  zoomOut: zoomedOut,
  zoomReset: () => DEFAULT_ZOOM,
}

const none: readonly Binding<ZoomCommand>[] = []

export function useWindowZoomInEffect(): void {
  const [zoom, choose] = zoomPreference.usePreference()
  const host = useContext(WindowZoomContext)
  useKeyBindings(host ? zoomShortcuts : none, (command) => choose(steps[command](zoom)))
  useLayoutEffect(() => {
    if (!host) return
    let latest = true
    host.apply(zoom).then(
      () => {
        if (!latest) return
        const root = document.documentElement
        root.style.setProperty("--desktop-zoom", String(zoom))
        root.dataset.zoom = String(zoom)
      },
      (error: unknown) => console.warn("The window did not zoom", error),
    )
    return () => {
      latest = false
    }
  }, [host, zoom])
}
