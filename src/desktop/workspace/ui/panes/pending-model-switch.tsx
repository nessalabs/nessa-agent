import { PendingModelSwitch } from "../../../../conversation"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectionForMessage } from "../../adapters/store/model-commands"
import { useSessionModels } from "../../adapters/store/remembered-session"
import { entry, viewSelection } from "../../application/workspace-state"
import { modelLabel } from "../../model/handoff"

export function SessionPendingSwitch({ sessionId }: { sessionId: string }) {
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
    <PendingModelSwitch
      className="workspace-pending-switch"
      from={{
        agent: fromAgent,
        modelName: modelLabel({ agent: fromAgent, model: fromModel }, models),
      }}
      to={{
        agent: toAgent,
        modelName: modelLabel({ agent: toAgent, model: staged.modelId }, models),
      }}
    />
  )
}
