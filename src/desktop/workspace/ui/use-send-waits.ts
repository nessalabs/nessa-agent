import { useDescribedAgents } from "../../../onboarding/ui/use-described-agents"
import { sendWaits } from "../adapters/store/commands"
import { useWorkspaceSelector } from "../adapters/store/hooks"
import { isSpeaking } from "../application/workspace-state"
import { useRememberedValue } from "../adapters/store/remembered-session"

export function useSendWaits(sessionId: string): boolean {
  useDescribedAgents()
  const live = useWorkspaceSelector(
    ({ workspace }) =>
      sendWaits(workspace, sessionId) || isSpeaking(workspace, sessionId),
  )
  return useRememberedValue(sessionId, live)
}
