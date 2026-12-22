import type { ReactNode } from "react"
import { Dialog } from "@nessa-ui/react/dialog"

export function ShareFrame({
  title,
  footer,
  onClose,
  children,
}: {
  title: string
  footer?: ReactNode
  onClose: () => void
  children: ReactNode
}) {
  return (
    <Dialog
      open
      size="md"
      title={title}
      {...(footer ? { footer } : {})}
      onOpenChange={(open) => {
        if (!open) onClose()
      }}
    >
      {children}
    </Dialog>
  )
}
