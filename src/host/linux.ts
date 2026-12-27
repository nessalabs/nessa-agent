import { WEST_HANDLE_WIDE, type HostFeatures } from "./features"

export const linux: HostFeatures = {
  kind: "linux",
  frost: "css",
  compositor: "layout",
  westHandleClass: WEST_HANDLE_WIDE,
  capturePointerOnWestHandle: false,
  animateMount: false,
  streamText: false,
  emptyState: true,
  flushOnTurn: true,
  filePicker: false,
}
