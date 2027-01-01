import { useState, type ReactNode, type RefObject } from "react"
import { Dialog } from "@nessa-ui/react/dialog"

const dialogHoldsWindow = () => document.body.style.pointerEvents === "none"

const keep = (event: Event) => event.preventDefault()

export function OverOpenDialog({
  focus,
  children,
}: {
  focus: RefObject<HTMLElement | null>
  children: ReactNode
}) {
  const [held] = useState(dialogHoldsWindow)
  if (!held) return children
  return (
    <Dialog
      open
      size="full"
      title="Settings"
      titleHidden
      showCloseButton={false}
      role="group"
      initialFocus={focus}
      overlayClassName="settings-over-dialog-layer"
      onEscapeKeyDown={keep}
      onInteractOutside={keep}
      onCloseAutoFocus={keep}
    >
      {children}
    </Dialog>
  )
}
