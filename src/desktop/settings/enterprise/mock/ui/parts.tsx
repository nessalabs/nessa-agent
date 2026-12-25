import { Fragment, useEffect, useRef, useState, type ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
  MenuSeparator,
} from "../../../../ui/menu"
import { DesktopIcon } from "../../../../ui/icons"
import type { Refusal } from "../model/enterprise-mock"
import "../../../../teams/ui/teams.css"
import "./enterprise-mock.css"
import { composing } from "../../../../ui/composing"

const refusals: Readonly<Record<Refusal, string>> = {
  not_allowed: "Only an admin can change this.",
  name_empty: "Give it a name.",
  enterprise_last_admin: "The enterprise needs an admin.",
  enterprise_of_one: "Create an enterprise first.",
  enterprise_has_orgs: "Remove the other organizations first.",
  org_not_joined: "That organization is leaving.",
  own_org: "Leave the enterprise instead.",
  not_own_org: "Only its own admins can change this.",
  person_unknown: "That person is gone.",
  self: "Ask another admin.",
  invite_unknown: "That invite is gone.",
  identity_source_mismatch: "Some people sign in another way.",
  enterprise_view_too_old: "Can’t reach the enterprise right now.",
}

export const refusalText = (refusal: Refusal | undefined) =>
  refusal ? refusals[refusal] : null

export interface Action {
  readonly label: string
  readonly onSelect: () => void
  readonly apart?: boolean
  readonly takesFocus?: boolean
}

const renameFrom: { trigger: HTMLElement | null } = { trigger: null }

const returnFocus = () =>
  window.requestAnimationFrame(() => {
    const trigger = renameFrom.trigger
    renameFrom.trigger = null
    if (trigger?.isConnected) trigger.focus()
  })

export function Actions({
  label,
  actions,
  inRow = true,
}: {
  label: string
  actions: readonly Action[]
  inRow?: boolean
}) {
  const focusMoves = useRef(false)
  const trigger = useRef<HTMLButtonElement>(null)
  if (actions.length === 0) return null
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button
          ref={trigger}
          variant="plain"
          size="icon-sm"
          className={inRow ? "teams-person-actions" : undefined}
          aria-label={label}
        >
          <DesktopIcon name="moreHorizontal" />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent
        align="end"
        onCloseAutoFocus={(event) => {
          if (!focusMoves.current) return
          focusMoves.current = false
          event.preventDefault()
        }}
      >
        {actions.map((action) => (
          <Fragment key={action.label}>
            {action.apart ? <MenuSeparator /> : null}
            <MenuItem
              data-close-immediately
              onSelect={() => {
                focusMoves.current = action.takesFocus === true
                renameFrom.trigger = focusMoves.current ? trigger.current : null
                action.onSelect()
              }}
            >
              {action.label}
            </MenuItem>
          </Fragment>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

export function NameField({
  name,
  label,
  renaming,
  onRename,
  onCancel,
  title,
}: {
  name: string
  label: string
  renaming: boolean
  onRename: (name: string) => void
  onCancel: () => void
  title?: boolean
}) {
  const [draft, setDraft] = useState(name)
  const input = useRef<HTMLInputElement>(null)
  useEffect(() => {
    if (!renaming) return
    setDraft(name)
    window.requestAnimationFrame(() => {
      input.current?.focus()
      input.current?.select()
    })
  }, [renaming, name])
  if (!renaming)
    return title ? (
      <h2 className="teams-title">{name}</h2>
    ) : (
      <span className="teams-row-name">{name}</span>
    )
  return (
    <input
      ref={input}
      className="teams-rename"
      data-person={title ? undefined : ""}
      aria-label={label}
      value={draft}
      onChange={(event) => setDraft(event.target.value)}
      onBlur={() => onRename(draft)}
      onKeyDown={(event) => {
        if (composing(event)) return
        if (event.key === "Enter") {
          onRename(draft)
          returnFocus()
        }
        if (event.key === "Escape") {
          event.preventDefault()
          onCancel()
          returnFocus()
        }
      }}
    />
  )
}

export function Section({
  title,
  action,
  children,
}: {
  title: string
  action?: ReactNode
  children: ReactNode
}) {
  return (
    <div className="teams-section">
      <div className="teams-section-head">
        <h3>{title}</h3>
        {action}
      </div>
      {children}
    </div>
  )
}

export function TextButton({
  children,
  onClick,
  disabled,
}: {
  children: ReactNode
  onClick: () => void
  disabled?: boolean
}) {
  return (
    <button
      type="button"
      className="teams-text-button"
      onClick={onClick}
      disabled={disabled}
    >
      {children}
    </button>
  )
}

export function Confirm({
  title,
  confirm,
  onConfirm,
  onCancel,
}: {
  title: string
  confirm: string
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
        if (!open) onCancel()
      }}
      footer={
        <>
          <Button variant="tinted" size="30" onClick={onCancel}>
            Cancel
          </Button>
          <Button variant="inverse" size="30" onClick={onConfirm}>
            {confirm}
          </Button>
        </>
      }
    />
  )
}
