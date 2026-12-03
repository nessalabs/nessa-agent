import { useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { sameOwner, type OwnerChoice, type TeamOwner } from "../model/owner"
import { OwnerChoices } from "./owner-choices"
import "./teams.css"

const retry = "That didn't go through. Try again."

export function MoveOwnerDialog({
  workName,
  choices,
  onMove,
  onMoved,
  onCancel,
  refusal = () => retry,
}: {
  workName: string
  choices: readonly OwnerChoice[]
  onMove: (owner: TeamOwner) => Promise<void>
  onMoved: () => void
  onCancel: () => void
  refusal?: (error: unknown) => string
}) {
  const current = choices.find((choice) => choice.current)?.owner
  const [picked, setPicked] = useState<TeamOwner | undefined>(current)
  const [sending, setSending] = useState(false)
  const [why, setWhy] = useState<string | null>(null)
  const target = picked && (!current || !sameOwner(picked, current)) ? picked : undefined
  const targetName = choices.find(
    (choice) => target && sameOwner(choice.owner, target),
  )?.name
  const move = (to: TeamOwner) => {
    setSending(true)
    setWhy(null)
    onMove(to).then(onMoved, (error: unknown) => {
      setWhy(refusal(error))
      setSending(false)
    })
  }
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
              if (target) move(target)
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
      <p className="teams-refusal" role="status">
        {why}
      </p>
    </Dialog>
  )
}
