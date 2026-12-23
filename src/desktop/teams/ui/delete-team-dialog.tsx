import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { useRef } from "react"
import { DesktopIcon } from "../../ui/icons"
import { countOf, type OwnedWork } from "../model/owner"
import type { DeleteBlock } from "../model/team-page"
import { childrenOf, type TeamTree } from "../model/team-tree"
import { TeamMark } from "./team-marks"
import "./teams.css"

export function DeleteTeamDialog({
  tree,
  teamId,
  owned,
  blocked,
  sending,
  onMoveWork,
  onOpenTeam,
  onDelete,
  onCancel,
}: {
  tree: TeamTree
  teamId: string
  owned: readonly OwnedWork[]
  blocked: DeleteBlock | undefined
  sending: boolean
  onMoveWork?: (workId: string) => void
  onOpenTeam: (teamId: string) => void
  onDelete: () => void
  onCancel: () => void
}) {
  const cancel = useRef<HTMLButtonElement>(null)
  const team = tree.byId.get(teamId)
  const name = team?.name ?? ""
  const inside = childrenOf(tree, teamId)
  const close = (open: boolean) => {
    if (!open && !sending) onCancel()
  }
  if (blocked === undefined)
    return (
      <Dialog
        open
        size="sm"
        title={`Delete ${name}?`}
        description="Its people leave the team. Their chats stay."
        initialFocus={cancel}
        className="teams-dialog"
        onOpenChange={close}
        footer={
          <>
            <Button
              ref={cancel}
              variant="tinted"
              size="30"
              shape="pill"
              disabled={sending}
              onClick={onCancel}
            >
              Cancel
            </Button>
            <Button
              variant="destructive"
              size="30"
              shape="pill"
              disabled={sending}
              onClick={onDelete}
            >
              Delete team
            </Button>
          </>
        }
      />
    )
  return (
    <Dialog
      open
      size="sm"
      initialFocus={cancel}
      title={
        blocked === "children"
          ? `${name} still has teams inside`
          : `${name} still owns work`
      }
      className="teams-dialog"
      onOpenChange={close}
      footer={
        <>
          <Button
            ref={cancel}
            variant="tinted"
            size="30"
            shape="pill"
            disabled={sending}
            onClick={onCancel}
          >
            Done
          </Button>
          <Button
            variant="destructive"
            size="30"
            shape="pill"
            disabled={sending}
            onClick={onDelete}
          >
            Delete team
          </Button>
        </>
      }
    >
      {(blocked === "owns" ? owned.length : inside.length) > 0 ? (
        <div className="teams-card">
          {(blocked === "owns" ? owned : []).map((work) => (
            <div key={work.id} className="teams-item">
              <DesktopIcon name="folder" className="teams-item-icon" />
              <span className="teams-row-text">
                <span className="teams-row-name">{work.name}</span>
                <span className="teams-row-detail">
                  {[
                    countOf(work.chats, "chat"),
                    work.issues > 0 ? countOf(work.issues, "issue") : "",
                  ]
                    .filter(Boolean)
                    .join(", ")}
                </span>
              </span>
              {onMoveWork ? (
                <button
                  type="button"
                  className="teams-text-button"
                  onClick={() => onMoveWork(work.id)}
                >
                  Move…
                </button>
              ) : null}
            </div>
          ))}
          {(blocked === "children" ? inside : []).map((child) => (
            <div key={child.id} className="teams-item">
              <TeamMark name={child.name} />
              <span className="teams-row-text">
                <span className="teams-row-name">{child.name}</span>
              </span>
              <button
                type="button"
                className="teams-text-button"
                onClick={() => onOpenTeam(child.id)}
              >
                Open
              </button>
            </div>
          ))}
        </div>
      ) : null}
    </Dialog>
  )
}
