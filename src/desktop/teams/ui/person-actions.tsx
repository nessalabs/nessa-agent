import { useRef, type RefObject } from "react"
import { Button } from "@nessa-ui/react/button"
import { composing } from "../../../dom/composing"
import { DesktopIcon } from "../../ui/icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
} from "../../ui/menu"
import type { TeamPerson } from "../model/owner"
import "./teams.css"

export function PersonActions({
  person,
  disabled,
  onRename,
  onRemove,
  onLimit,
  onClosed,
}: {
  person: TeamPerson
  disabled: boolean
  onRename?: (revision: number, trigger: HTMLElement | null) => void
  onRemove?: (membershipId: string) => void
  onLimit?: (anchor: HTMLElement) => void
  onClosed: () => void
}) {
  const renaming = useRef(false)
  const limiting = useRef(false)
  const trigger = useRef<HTMLButtonElement>(null)
  const { revision, membershipId } = person
  const rename = revision === undefined ? undefined : onRename
  const remove = membershipId === undefined ? undefined : onRemove
  if (!rename && !remove && !onLimit) return null
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button
          ref={trigger}
          variant="plain"
          size="icon-sm"
          className="teams-person-actions"
          aria-label={`Actions for ${person.name}`}
          disabled={disabled}
        >
          <DesktopIcon name="moreHorizontal" />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent
        align="end"
        onCloseAutoFocus={(event) => {
          if (limiting.current) {
            limiting.current = false
            event.preventDefault()
            return
          }
          if (!renaming.current) return
          renaming.current = false
          event.preventDefault()
          onClosed()
        }}
      >
        {rename && revision !== undefined ? (
          <MenuItem
            data-close-immediately
            onSelect={() => {
              renaming.current = true
              rename(revision, trigger.current)
            }}
          >
            Rename
          </MenuItem>
        ) : null}
        {onLimit ? (
          <MenuItem
            data-close-immediately
            onSelect={() => {
              limiting.current = true
              if (trigger.current) onLimit(trigger.current)
            }}
          >
            Set cost limit…
          </MenuItem>
        ) : null}
        {remove && membershipId !== undefined ? (
          <MenuItem data-close-immediately onSelect={() => remove(membershipId)}>
            Remove from group
          </MenuItem>
        ) : null}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

export function PersonNameField({
  fieldRef,
  draft,
  onEdit,
  onCommit,
  onCancel,
}: {
  fieldRef: RefObject<HTMLInputElement | null>
  draft: string
  onEdit: (draft: string) => void
  onCommit: () => void
  onCancel: () => void
}) {
  return (
    <input
      ref={fieldRef}
      className="teams-rename"
      data-person
      aria-label="Person's name"
      value={draft}
      onChange={(event) => onEdit(event.target.value)}
      onBlur={() => {
        if (document.hasFocus()) onCommit()
      }}
      onKeyDown={(event) => {
        if (composing(event)) return
        if (event.key === "Enter") onCommit()
        if (event.key === "Escape") {
          event.preventDefault()
          onCancel()
        }
      }}
    />
  )
}
