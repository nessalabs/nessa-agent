import { useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { sameOwner, type OwnerChoice, type TeamOwner } from "../model/owner"
import type { Shown } from "../model/team-reads"
import { OwnerChoices } from "./owner-choices"
import { ReadFailure } from "./read-failure"
import "./teams.css"

const retry = "That didn't go through. Try again."

export function MoveOwnerDialog({
  workName,
  choices: read,
  onMove,
  onMoved,
  onCancel,
  refusal = () => retry,
}: {
  workName: string
  choices: Shown<readonly OwnerChoice[]>
  onMove: (owner: TeamOwner) => Promise<void>
  onMoved: () => void
  onCancel: () => void
  refusal?: (error: unknown) => string
}) {
  const choices = read.kind === "read" ? read.value : []
  const current = choices.find((choice) => choice.current)?.owner
  const [picked, setPicked] = useState<TeamOwner | undefined>()
  const chosen = picked ?? current
  const [sending, setSending] = useState(false)
  const [why, setWhy] = useState<string | null>(null)
  const target = chosen && (!current || !sameOwner(chosen, current)) ? chosen : undefined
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
      size="md"
      title={`Move ${workName}`}
      className="teams-dialog"
      onOpenChange={(open) => {
        if (!open && !sending) onCancel()
      }}
      footer={
        <>
          <Button
            variant="tinted"
            size="30"
            shape="pill"
            disabled={sending}
            onClick={onCancel}
          >
            Cancel
          </Button>
          <Button
            variant="inverse"
            size="30"
            shape="pill"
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
      {read.kind === "failed" ? (
        <ReadFailure text="Who it can move to couldn’t be read." retry={read.retry} />
      ) : null}
      {read.kind === "read" ? (
        <OwnerChoices
          label="New owner"
          choices={choices}
          picked={chosen}
          onPick={setPicked}
          disabled={sending}
        />
      ) : null}
      <p className="teams-refusal" role="status">
        {why}
      </p>
    </Dialog>
  )
}
