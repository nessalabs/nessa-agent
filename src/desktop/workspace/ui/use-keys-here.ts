import { useContext } from "react"
import { SecretsContext } from "../../secrets"
import { teamChat } from "../adapters/store/profile-commands"
import { useWorkspaceSelector } from "../adapters/store/hooks"
import { selectTranscript } from "../adapters/store/selectors"
import { chatGateway } from "../application/workspace-state"
import { LOCAL_GATEWAY_ID } from "../model/gateway-id"

export function useOwnChatHere(sessionId: string): boolean {
  return useWorkspaceSelector(
    (state) =>
      chatGateway(state.workspace, sessionId) === LOCAL_GATEWAY_ID &&
      !teamChat(state.workspace, sessionId),
  )
}

export function useOwnFolderHere(sessionId: string): boolean {
  const isOwn = useOwnChatHere(sessionId)
  const worksHere = useWorkspaceSelector(
    (state) =>
      (selectTranscript(state, sessionId)?.lease?.environment ?? "here") === "here",
  )
  return isOwn && worksHere
}

export function useKeysHere(sessionId: string): boolean {
  const kept = useContext(SecretsContext) !== undefined
  const isHere = useOwnFolderHere(sessionId)
  return kept && isHere
}
