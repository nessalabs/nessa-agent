import { createRoot, type Root } from "react-dom/client"
import { reportWithComponents } from "../startup/ui/render-error"
import { recordWindowFailures, type RecordWindowFailure } from "./window-failures"

export function recordedRoot(container: Element, record: RecordWindowFailure): Root {
  recordWindowFailures(window, record)
  return createRoot(container, {
    onUncaughtError: reportWithComponents,
    onCaughtError: reportWithComponents,
  })
}
