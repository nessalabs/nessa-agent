import { createRoot, type Root } from "react-dom/client"
import { reportWithComponents } from "../startup/ui/render-error"
import { recordWindowFailures, type RecordWindowFailure } from "./window-failures"

export interface RecordedWindow {
  readonly rootIn: (container: Element) => Root
}

export function recordedWindow(record: RecordWindowFailure): RecordedWindow {
  recordWindowFailures(window, record)
  return {
    rootIn: (container) =>
      createRoot(container, {
        onUncaughtError: reportWithComponents,
        onCaughtError: reportWithComponents,
      }),
  }
}
