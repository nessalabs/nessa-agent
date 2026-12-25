import { useDescribedAgents } from "../../../onboarding/ui/use-described-agents"
import { sendWaits } from "../adapters/store/commands"
import { useWorkspaceSelector } from "../adapters/store/hooks"
import { useRememberedValue } from "../adapters/store/remembered-session"

export function useSendWaits(sessionId: string): boolean {
  useDescribedAgents()
  const live = useWorkspaceSelector((state) => sendWaits(state.workspace, sessionId))
  return useRememberedValue(sessionId, live)
}
