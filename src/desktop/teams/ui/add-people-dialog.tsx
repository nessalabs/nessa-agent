import { Button } from "@nessa-ui/react/button"
import { CheckboxList } from "@nessa-ui/react/checkbox-list"
import { Dialog } from "@nessa-ui/react/dialog"
import type { TeamPerson } from "../model/owner"
import type { Shown } from "../model/team-reads"
import type { PeopleList } from "./people-section"
import { ReadFailure } from "./read-failure"
import "./teams.css"

export function AddPeopleDialog({
  teamName,
  people,
  everyone,
  picks,
  sending,
  onPick,
  onAdd,
  onCancel,
}: {
  teamName: string
  people: Shown<PeopleList>
  everyone: Shown<readonly TeamPerson[]>
  picks: readonly string[]
  sending: boolean
  onPick: (membershipIds: readonly string[]) => void
  onAdd: () => void
  onCancel: () => void
}) {
  const failed =
    everyone.kind === "failed" ? everyone : people.kind === "failed" ? people : undefined
  const outside =
    everyone.kind === "read" && people.kind === "read"
      ? everyone.value.filter(
          (person) =>
            person.membershipId !== undefined &&
            !people.value.people.some(
              (each) => each.membershipId === person.membershipId,
            ),
        )
      : undefined
  return (
    <Dialog
      open
      size="sm"
      title={`Add people to ${teamName}`}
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
            disabled={picks.length === 0 || sending}
            onClick={onAdd}
          >
            Add
          </Button>
        </>
      }
    >
      {failed ? (
        <ReadFailure text="People couldn’t be read." retry={failed.retry} />
      ) : outside === undefined ? (
        <p className="settings-empty-line" role="status" />
      ) : (
        <CheckboxList
          aria-label="People"
          value={picks}
          disabled={sending}
          count={false}
          onValueChange={onPick}
          emptyMessage="Everyone is already in this team."
          options={outside.map((person) => ({
            value: person.membershipId ?? person.principalId,
            label: person.you ? `${person.name} (you)` : person.name,
          }))}
        />
      )}
    </Dialog>
  )
}
