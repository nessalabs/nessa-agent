import { useContext } from "react"
import { SecretsContext } from "../../secrets"
import { teamChat } from "../adapters/store/profile-commands"
import { useWorkspaceSelector } from "../adapters/store/hooks"
import { chatGateway } from "../application/workspace-state"
import { LOCAL_GATEWAY_ID } from "../model/gateway-id"

export function useKeysHere(sessionId: string): boolean {
  const kept = useContext(SecretsContext) !== undefined
  const isOwn = useWorkspaceSelector(
    (state) =>
      chatGateway(state.workspace, sessionId) === LOCAL_GATEWAY_ID &&
      !teamChat(state.workspace, sessionId),
  )
  return kept && isOwn
}
