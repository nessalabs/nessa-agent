import { useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
  MenuRadioGroup,
  MenuRadioItem,
  MenuSeparator,
  MenuSub,
  MenuSubContent,
  MenuSubTrigger,
} from "../../ui/menu"
import { useClock } from "../../../clock"
import { DesktopIcon } from "../../ui/icons"
import { OwnerMark } from "../../teams"
import {
  accessLabels,
  endChoices,
  endFromDateField,
  shareAccesses,
  shareStatus,
  subjectKey,
  subjectName,
  subjectOrganization,
  type Candidates,
  type Share,
  type ShareAccess,
} from "../model/shares"
import "./shares.css"

/** A change the person asks of one share row; the caller sends it. */
export type RowChange =
  | { readonly access: ShareAccess; readonly endsAtMs: number | undefined }
  | { readonly access: null }

/**
 * One share: who it is with, and its access and end on the right. Its menu
 * changes the access, the end date, or removes it. An ended share is dimmed;
 * picking an access shares it again with no end.
 */
export function ShareRow({
  share,
  candidates,
  busy,
  onChange,
}: {
  share: Share
  candidates: Candidates | undefined
  busy: boolean
  onChange: (change: RowChange) => void
}) {
  const name = subjectName(share.subject, candidates)
  const organization = subjectOrganization(share.subject, candidates)
  const now = useClock()
  const [picking, setPicking] = useState(false)
  const keptEnd = share.ended ? undefined : share.endsAtMs
  return (
    <div
      className="teams-item shares-row"
      data-share-row={subjectKey(share.subject)}
      data-ended={share.ended || undefined}
    >
      <OwnerMark owner={share.subject} name={name} />
      <span className="teams-row-text">
        <span className="teams-row-name">{name}</span>
        {organization ? (
          <span className="teams-row-detail">In {organization.name}</span>
        ) : null}
      </span>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <button
            type="button"
            className="shares-row-status"
            disabled={busy}
            aria-label={`${name}: ${shareStatus(share)}`}
          >
            <span>{shareStatus(share)}</span>
            <DesktopIcon name="chevronDown" />
          </button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end">
          <MenuRadioGroup
            value={share.ended ? "" : share.access}
            onValueChange={(next) => {
              const access = shareAccesses.find((each) => each === next)
              if (access) onChange({ access, endsAtMs: keptEnd })
            }}
          >
            {shareAccesses.map((access) => (
              <MenuRadioItem key={access} value={access} data-access={access}>
                {accessLabels[access]}
              </MenuRadioItem>
            ))}
          </MenuRadioGroup>
          <MenuSeparator />
          <MenuSub>
            <MenuSubTrigger>Change end date</MenuSubTrigger>
            <MenuSubContent sideOffset={4}>
              <MenuItem
                onSelect={() => onChange({ access: share.access, endsAtMs: undefined })}
              >
                No end date
              </MenuItem>
              {endChoices(now()).map((choice) => (
                <MenuItem
                  key={choice.label}
                  onSelect={() =>
                    onChange({ access: share.access, endsAtMs: choice.endsAtMs })
                  }
                >
                  {choice.label}
                </MenuItem>
              ))}
              <MenuItem data-close-immediately onSelect={() => setPicking(true)}>
                Pick a date…
              </MenuItem>
            </MenuSubContent>
          </MenuSub>
          <MenuSeparator />
          <MenuItem data-remove-share onSelect={() => onChange({ access: null })}>
            Remove
          </MenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      {picking ? (
        <PickDateDialog
          onPick={(endsAtMs) => {
            setPicking(false)
            onChange({ access: share.access, endsAtMs })
          }}
          onCancel={() => setPicking(false)}
        />
      ) : null}
    </div>
  )
}

/** A date for a share to end on: the end of that day, in the person's time zone. */
export function PickDateDialog({
  onPick,
  onCancel,
}: {
  onPick: (endsAtMs: number) => void
  onCancel: () => void
}) {
  const [value, setValue] = useState("")
  const picked = endFromDateField(value)
  return (
    <Dialog
      open
      size="sm"
      title="Ends"
      className="teams-dialog shares-dialog"
      onOpenChange={(open) => {
        if (!open) onCancel()
      }}
      footer={
        <>
          <Button variant="tinted" size="30" onClick={onCancel}>
            Cancel
          </Button>
          <Button
            variant="inverse"
            size="30"
            disabled={picked === undefined}
            onClick={() => {
              if (picked !== undefined) onPick(picked)
            }}
          >
            Done
          </Button>
        </>
      }
    >
      <input
        type="date"
        className="shares-date"
        aria-label="End date"
        value={value}
        onChange={(event) => setValue(event.target.value)}
      />
    </Dialog>
  )
}
