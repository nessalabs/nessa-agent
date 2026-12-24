import { useMemo } from "react"
import { shallowEqual } from "react-redux"
import { Dialog } from "@nessa-ui/react/dialog"
import { AgentMark } from "../../../onboarding/ui/agent-mark"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { parseQualifiedId } from "../../workspace/model/gateway-id"
import { agentName, agentOf } from "../../workspace/model/workspace-index"
import type { LeadPick } from "../application/ports"
import {
  channelOf,
  channelStartsOn,
  modelsWhere,
} from "../../workspace/application/workspace-state"
import { leadChoices } from "./lead-choice"
import { ThreadAvatar } from "./thread-avatar"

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
  onPick: (lead: LeadPick) => void
}) {
  const sessions = useProjectThreads(project)
  const startsOn = useWorkspaceSelector((state) =>
    channelStartsOn(state.workspace, project),
  )
  const agents = useWorkspaceSelector(
    (state) => channelOf(state.workspace, project)?.agents,
  )
  const models = useWorkspaceSelector((state) => modelsWhere(state.workspace, project))
  const choices = useMemo(
    () => leadChoices(models, startsOn, agents),
    [models, startsOn, agents],
  )
  return (
    <Dialog
      open
      size="sm"
      className="issues-thread-dialog"
      title="Hand it to an agent"
      description="Starts a thread that leads the work and posts updates here."
      onOpenChange={(next) => {
        if (!next) onClose()
      }}
    >
      <ul className="issues-thread-choices" aria-label="Start a new thread">
        {choices.map((choice) => (
          <li key={choice.agent}>
            <button
              type="button"
              className="issue-thread"
              onClick={() => onPick({ startLead: choice.start })}
            >
              <span className="issue-agent-mark">
                <AgentMark id={choice.agent} name={agentName(choice.agent)} />
              </span>
              <span className="issue-who-name">{agentName(choice.agent)}</span>
              <span className="issue-thread-role">New thread</span>
            </button>
          </li>
        ))}
      </ul>
      {sessions.length > 0 ? (
        <>
          <p className="issues-thread-heading">Or a thread already in this project</p>
          <ul className="issues-thread-choices" aria-label="Threads in this project">
            {sessions.map((session) => (
              <li key={session.id}>
                <button
                  type="button"
                  className="issue-thread"
                  onClick={() =>
                    onPick({ sessionId: parseQualifiedId(session.id).rawId })
                  }
                >
                  <ThreadAvatar sessionId={session.id} name={session.title} />
                  <span className="issue-who-name">{session.title || "Untitled"}</span>
                  <span className="issue-thread-role">
                    {agentName(agentOf(session.model))}
                  </span>
                </button>
              </li>
            ))}
          </ul>
        </>
      ) : null}
    </Dialog>
  )
}
