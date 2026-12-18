import type { ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { Input } from "@nessa-ui/react/input"
import "../../../teams/ui/teams.css"
import "./enterprise.css"

export function DialogStep({
  title,
  back,
  next,
  nextLabel,
  onCancel,
  children,
}: {
  title: string
  back?: () => void
  next: (() => void) | undefined
  nextLabel: string
  onCancel: () => void
  children?: ReactNode
}) {
  return (
    <Dialog
      open
      size="sm"
      title={title}
      className="teams-dialog enterprise-dialog"
      onOpenChange={(open) => {
        if (!open) onCancel()
      }}
      footer={
        <>
          <Button variant="tinted" size="30" shape="pill" onClick={back ?? onCancel}>
            {back ? "Back" : "Cancel"}
          </Button>
          <Button
            variant="inverse"
            size="30"
            shape="pill"
            disabled={!next}
            onClick={next}
          >
            {nextLabel}
          </Button>
        </>
      }
    >
      {children}
    </Dialog>
  )
}

export function TextInput({
  label,
  value,
  onChange,
  onEnter,
  disabled,
}: {
  label: string
  value: string
  onChange: (value: string) => void
  onEnter?: () => void
  disabled?: boolean
}) {
  return (
    <Input
      disabled={disabled}
      className="enterprise-input"
      type="text"
      aria-label={label}
      placeholder={label}
      autoFocus
      autoComplete="off"
      value={value}
      onChange={(event) => onChange(event.target.value)}
      onKeyDown={(event) => {
        if (event.key === "Enter" && !event.nativeEvent.isComposing && onEnter) onEnter()
      }}
    />
  )
}
