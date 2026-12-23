import { useDescribedAgents } from "../../../onboarding/ui/use-described-agents"
import { sendWaits } from "../adapters/store/commands"
import { useWorkspaceSelector } from "../adapters/store/hooks"
import { useRememberedValue } from "../adapters/store/remembered-session"

/**
 * Whether Send in this session's box has to wait (`sendWaits`). The described
 * agents are part of the answer and are held outside the workspace's store,
 * so their arrival reads it again.
 */
export function useSendWaits(sessionId: string): boolean {
  useDescribedAgents()
  const live = useWorkspaceSelector((state) => sendWaits(state.workspace, sessionId))
  return useRememberedValue(sessionId, live)
}
