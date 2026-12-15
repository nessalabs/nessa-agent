import { AgentMark } from "../../../../onboarding/ui/agent-mark"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectionForMessage } from "../../adapters/store/model-commands"
import { useSessionModels } from "../../adapters/store/remembered-session"
import { entry, viewSelection } from "../../application/workspace-state"
import { modelLabel } from "../../model/handoff"
import { agentName } from "../../model/workspace-index"

export function PendingModelSwitch({ sessionId }: { sessionId: string }) {
  const staged = useWorkspaceSelector(({ workspace }) =>
    entry(workspace.stagedModels, sessionId),
  )
  const fromAgent = useWorkspaceSelector(
    ({ workspace }) => viewSelection(workspace, sessionId)?.agent,
  )
  const fromModel = useWorkspaceSelector(
    ({ workspace }) => viewSelection(workspace, sessionId)?.modelId,
  )
  const toAgent = useWorkspaceSelector(({ workspace }) =>
    staged ? selectionForMessage(workspace, sessionId, staged)?.agent : undefined,
  )
  const switching = useWorkspaceSelector(({ workspace }) => {
    const choice = entry(workspace.modelChoices, sessionId)
    return choice?.state === "asking" && choice.model === staged
  })
  const models = useSessionModels(sessionId)
  if (switching || !staged || !fromAgent || !fromModel || !toAgent) return null
  if (fromAgent === toAgent && fromModel === staged.modelId) return null

  return (
    <div className="workspace-pending-switch" role="status" data-pending-model-switch>
      <span className="font-medium">Pending switch</span>
      <span className="workspace-pending-switch-model">
        <span>from</span>
        <AgentMark id={fromAgent} name={agentName(fromAgent)} />
        {modelLabel({ agent: fromAgent, model: fromModel }, models)}
      </span>
      <span className="workspace-pending-switch-model">
        <span>to</span>
        <AgentMark id={toAgent} name={agentName(toAgent)} />
        {modelLabel({ agent: toAgent, model: staged.modelId }, models)}
      </span>
    </div>
  )
}
