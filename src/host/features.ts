export type HostKind = "macos" | "linux" | "browser" | "other"

export type FrostKind = "native" | "css"

export type CompositorKind = "layer" | "layout"

export interface HostFeatures {
  readonly kind: HostKind
  readonly frost: FrostKind
  readonly compositor: CompositorKind
  readonly westHandleClass: string
  readonly capturePointerOnWestHandle: boolean
  readonly animateMount: boolean
  readonly streamText: boolean
  readonly emptyState: boolean
  readonly flushOnTurn: boolean
  readonly filePicker: boolean
}

export const WEST_HANDLE_NARROW = "nessa-west-handle nessa-west-handle-narrow"
export const WEST_HANDLE_WIDE = "nessa-west-handle nessa-west-handle-wide"
