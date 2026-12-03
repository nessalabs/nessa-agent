import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { moveTargets, type TeamTree } from "../model/team-tree"
import { RadioList } from "./radio-list"
import { TeamMark } from "./team-marks"
import "./teams.css"

export function MoveIntoDialog({
  tree,
  teamId,
  pick,
  sending,
  onPick,
  onMove,
  onCancel,
  maxDepth,
}: {
  tree: TeamTree
  teamId: string
  pick: string | undefined
  sending: boolean
  onPick: (parentId: string) => void
  onMove: () => void
  onCancel: () => void
  maxDepth?: number
}) {
  const team = tree.byId.get(teamId)
  const targets = moveTargets(tree, teamId, maxDepth)
  const chosen = pick ?? targets.find((target) => target.current)?.team.id
  const changed = pick !== undefined && pick !== team?.parentId
  return (
    <Dialog
      open
      size="sm"
      title={`Move ${team?.name ?? ""} into`}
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
            disabled={!changed || sending}
            onClick={onMove}
          >
            Move
          </Button>
        </>
      }
    >
      <RadioList
        label="Teams"
        disabled={sending}
        items={targets.map((target) => ({
          key: target.team.id,
          checked: chosen === target.team.id,
          onPick: () => onPick(target.team.id),
          style: {
            paddingInlineStart: `calc(var(--teams-row-inset) + ${target.depth} * var(--teams-indent))`,
          },
          content: (
            <>
              <TeamMark name={target.team.name} small />
              <span className="teams-row-text">
                <span className="teams-row-name">{target.team.name}</span>
              </span>
            </>
          ),
        }))}
      />
    </Dialog>
  )
}
