import { Fragment, type ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
  MenuSeparator,
} from "../../../ui/menu"
import { DesktopIcon } from "../../../ui/icons"
import "../../../teams/ui/teams.css"

export interface Action {
  readonly label: string
  readonly onSelect: () => void
  readonly apart?: boolean
}

export function Actions({
  label,
  actions,
}: {
  label: string
  actions: readonly Action[]
}) {
  if (actions.length === 0) return null
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button variant="plain" size="icon-sm" aria-label={label}>
          <DesktopIcon name="moreHorizontal" />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end">
        {actions.map((action) => (
          <Fragment key={action.label}>
            {action.apart ? <MenuSeparator /> : null}
            <MenuItem data-close-immediately onSelect={action.onSelect}>
              {action.label}
            </MenuItem>
          </Fragment>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

export function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div className="teams-section">
      <div className="teams-section-head">
        <h3>{title}</h3>
      </div>
      {children}
    </div>
  )
}

export function Confirm({
  title,
  confirm,
  busy,
  onConfirm,
  onCancel,
}: {
  title: string
  confirm: string
  busy: boolean
  onConfirm: () => void
  onCancel: () => void
}) {
  return (
    <Dialog
      open
      size="sm"
      title={title}
      className="teams-dialog"
      onOpenChange={(open) => {
        if (!open && !busy) onCancel()
      }}
      footer={
        <>
          <Button
            variant="tinted"
            size="30"
            shape="pill"
            disabled={busy}
            onClick={onCancel}
          >
            Cancel
          </Button>
          <Button
            variant="inverse"
            size="30"
            shape="pill"
            disabled={busy}
            onClick={onConfirm}
          >
            {confirm}
          </Button>
        </>
      }
    />
  )
}
