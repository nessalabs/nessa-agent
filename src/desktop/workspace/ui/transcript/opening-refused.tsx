import { useState } from "react"
import { AgentMarkCard } from "../../../../provider-authentication/ui/agent-mark-card"
import { AgentActionButton } from "../../../../provider-authentication/ui/agent-action-card"
import { retryOpening } from "../../adapters/store/commands"
import { useWorkspaceDispatch } from "../../adapters/store/hooks"
import { useRetryMessage } from "../decisions/decision-answers"
import { agentName } from "../../model/workspace-index"

export function OpeningRefused({
  sessionId,
  agent,
}: {
  sessionId: string
  agent: string
}) {
  const dispatch = useWorkspaceDispatch()
  const retry = useRetryMessage(sessionId)
  const [retrying, setRetrying] = useState(false)
  return (
    <AgentMarkCard
      agent={agent}
      name={agentName(agent)}
      title="Error opening chat"
      line={<p>Retry continues this chat with a new agent.</p>}
      actions={
        <AgentActionButton
          className="is-primary"
          disabled={retrying}
          data-opening-retry=""
          onClick={() => {
            setRetrying(true)
            void dispatch(retryOpening({ sessionId, retry })).finally(() =>
              setRetrying(false),
            )
          }}
        >
          Retry
        </AgentActionButton>
      }
    />
  )
}
