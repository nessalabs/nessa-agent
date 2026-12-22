import { useContext, type ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { ReturnFocus } from "./return-focus"
import "./publish.css"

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
  const onReturnFocus = useContext(ReturnFocus)
  return (
    <Dialog
      open
      size="md"
      title={title}
      className="publish-dialog"
      footer={footer}
      {...(onReturnFocus ? { onReturnFocus } : {})}
      onOpenChange={(open) => {
        if (!open) onClose()
      }}
    >
      {children}
    </Dialog>
  )
}

export function FrameCancel({
  label = "Cancel",
  onClick,
}: {
  label?: string
  onClick: () => void
}) {
  return (
    <Button variant="tinted" size="30" onClick={onClick}>
      {label}
    </Button>
  )
}
