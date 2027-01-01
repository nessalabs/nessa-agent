import { useLayoutEffect, useState, type ReactNode } from "react"
import { Dialog } from "@nessa-ui/react/dialog"

const openModals =
  '[data-slot="dialog-overlay"][data-state="open"], [data-slot="focus-view-overlay"][data-state="open"]'

const keep = (event: Event) => event.preventDefault()

export function OverOpenDialog({ children }: { children: ReactNode }) {
  const [over, setOver] = useState<boolean>()
  useLayoutEffect(() => setOver(document.querySelector(openModals) !== null), [])
  if (over === undefined) return null
  if (!over) return children
  return (
    <Dialog
      open
      size="full"
      title="Settings"
      titleHidden
      showCloseButton={false}
      role="group"
      aria-modal={undefined}
      overlayClassName="settings-over-dialog-layer"
      onOpenAutoFocus={(event) => {
        const settings =
          event.currentTarget instanceof HTMLElement
            ? event.currentTarget.querySelector<HTMLElement>(".settings")
            : null
        if (!settings) return
        event.preventDefault()
        settings.focus()
      }}
      onEscapeKeyDown={keep}
      onInteractOutside={keep}
      onCloseAutoFocus={keep}
    >
      {children}
    </Dialog>
  )
}
