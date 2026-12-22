import type { ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { setMock } from "./model"

const close = () => setMock({ dialog: null, docAsk: null })

export function Frame({
  title,
  footer,
  children,
}: {
  title: string
  footer?: ReactNode
  children: ReactNode
}) {
  return (
    <Dialog
      open
      size="md"
      title={title}
      className="pm-dialog"
      footer={footer}
      onOpenChange={(open) => {
        if (!open) close()
      }}
    >
      {children}
    </Dialog>
  )
}

export function Cancel({ label = "Cancel" }: { label?: string }) {
  return (
    <Button variant="tinted" size="30" onClick={close}>
      {label}
    </Button>
  )
}
