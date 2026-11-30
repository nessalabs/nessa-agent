/**
 * Which of the project's threads leads an issue: asked when a card is
 * dropped on Working, and by Hand off on the issue page.
 */
import { shallowEqual } from "react-redux"
import { Dialog } from "@nessa-ui/react/dialog"
import { RandomAvatar } from "@nessa-ui/react/random-avatar"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { parseQualifiedId } from "../../workspace/model/gateway-id"
import { agentName, agentOf } from "../../workspace/model/workspace-index"

/** The project's threads, most recently active first, at most 50. */
export function useProjectThreads(project: string) {
  return useWorkspaceSelector(
    (state) =>
      Object.values(state.workspace.sessions)
        .filter((session) => session.channelId === project)
        .sort((a, b) => b.updatedAt - a.updatedAt)
        .slice(0, 50),
    shallowEqual,
  )
}

export function ThreadPicker({
  project,
  onClose,
  onPick,
}: {
  project: string
  onClose: () => void
  onPick: (threadId: string) => void
}) {
  const sessions = useProjectThreads(project)
  return (
    <Dialog
      open
      size="sm"
      className="issues-thread-dialog"
      title="Hand it to which thread?"
      description="The thread leads the work and posts its updates here."
      onOpenChange={(next) => {
        if (!next) onClose()
      }}
    >
      {sessions.length === 0 ? (
        <p className="issue-detail-quiet">
          This project has no threads yet. Start one first.
        </p>
      ) : (
        <ul className="issues-thread-choices">
          {sessions.map((session) => (
            <li key={session.id}>
              <button
                type="button"
                className="issue-thread"
                onClick={() => onPick(parseQualifiedId(session.id).rawId)}
              >
                <RandomAvatar
                  className="issue-avatar"
                  seed={session.id}
                  name={session.title}
                />
                <span className="issue-who-name">{session.title || "Untitled"}</span>
                <span className="issue-thread-role">
                  {agentName(agentOf(session.model))}
                </span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </Dialog>
  )
}
