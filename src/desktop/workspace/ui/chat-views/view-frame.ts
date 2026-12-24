import type { FocusViewSideChat } from "@nessa-ui/react/focus-view"

export interface ViewFrame {
  readonly onClose: () => void
  readonly sidebarHidden: boolean
  readonly onSidebarHiddenChange: (hidden: boolean) => void
  readonly sideChat: FocusViewSideChat | undefined
  readonly container: HTMLElement | null
}
