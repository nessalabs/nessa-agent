import { WEST_HANDLE_NARROW, type HostFeatures } from "./features"

export const browser: HostFeatures = {
  kind: "browser",
  frost: "css",
  compositor: "layer",
  westHandleClass: WEST_HANDLE_NARROW,
  capturePointerOnWestHandle: true,
  animateMount: true,
  streamText: true,
  emptyState: true,
  flushOnTurn: false,
  filePicker: false,
}
