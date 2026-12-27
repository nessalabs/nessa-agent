import type { ConversationSelection } from "../../conversation"
import type {
  ConversationChoices,
  FollowConversationChoices,
} from "../adapters/agent-choices"
import * as React from "react"

export function useConversationChoices(
  available: boolean,
  follow: FollowConversationChoices,
): ConversationChoices | null {
  const [choices, setChoices] = React.useState<ConversationChoices | null>(null)
  React.useEffect(() => {
    if (!available) {
      setChoices(null)
      return
    }
    return follow(setChoices)
  }, [available, follow])
  return choices
}

export function useBindCatalogFallback({
  id,
  selection,
  serverConversationId,
  agent,
  model,
  setSelection,
}: {
  id: string
  selection?: ConversationSelection
  serverConversationId?: string
  agent?: string
  model?: string
  setSelection: (id: string, selection: ConversationSelection) => void
}): void {
  React.useLayoutEffect(() => {
    if (serverConversationId || selection) return
    if (agent && model) setSelection(id, { agent, model, approvalMode: "ask" })
  }, [id, selection, serverConversationId, agent, model, setSelection])
}
