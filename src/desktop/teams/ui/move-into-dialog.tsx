import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { DesktopIcon } from "../../ui/icons"
import { everyTeam, type TeamTree } from "../model/team-tree"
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
}: {
  tree: TeamTree
  teamId: string
  pick: string | undefined
  sending: boolean
  onPick: (parentId: string) => void
  onMove: () => void
  onCancel: () => void
}) {
  const team = tree.byId.get(teamId)
  const targets = everyTeam(tree)
  const chosen = pick ?? team?.parentId ?? undefined
  const changed = pick !== undefined && pick !== team?.parentId
  return (
    <Dialog
      open
      size="md"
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
        label="Groups"
        disabled={sending}
        items={[
          {
            key: tree.root.groupId,
            checked: chosen === tree.root.groupId,
            onPick: () => onPick(tree.root.groupId),
            content: (
              <>
                <DesktopIcon name="workspace" className="teams-item-icon" />
                <span className="teams-row-text">
                  <span className="teams-row-name">Top level</span>
                </span>
              </>
            ),
          },
          ...targets.map((target) => ({
            key: target.team.groupId,
            checked: chosen === target.team.groupId,
            onPick: () => onPick(target.team.groupId),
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
          })),
        ]}
      />
    </Dialog>
  )
}
