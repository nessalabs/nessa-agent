import { useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { sameOwner, type OwnerChoice, type TeamOwner } from "../model/owner"
import { OwnerChoices } from "./owner-choices"
import "./teams.css"

export function MoveOwnerDialog({
  workName,
  choices,
  sending,
  onMove,
  onCancel,
}: {
  workName: string
  choices: readonly OwnerChoice[]
  sending: boolean
  onMove: (owner: TeamOwner) => void
  onCancel: () => void
}) {
  const current = choices.find((choice) => choice.current)?.owner
  const [picked, setPicked] = useState<TeamOwner | undefined>(current)
  const target = picked && (!current || !sameOwner(picked, current)) ? picked : undefined
  const targetName = choices.find(
    (choice) => target && sameOwner(choice.owner, target),
  )?.name
  return (
    <Dialog
      open
      size="sm"
      title={`Move ${workName}`}
      className="teams-dialog"
      onOpenChange={(open) => {
        if (!open && !sending) onCancel()
      }}
      footer={
        <>
          <Button variant="tinted" size="30" disabled={sending} onClick={onCancel}>
            Cancel
          </Button>
          <Button
            variant="inverse"
            size="30"
            disabled={target === undefined || sending}
            onClick={() => {
              if (target) onMove(target)
            }}
          >
            {targetName ? `Move to ${targetName}` : "Move"}
          </Button>
        </>
      }
    >
      <OwnerChoices
        label="New owner"
        choices={choices}
        picked={picked}
        onPick={setPicked}
        disabled={sending}
      />
    </Dialog>
  )
}
