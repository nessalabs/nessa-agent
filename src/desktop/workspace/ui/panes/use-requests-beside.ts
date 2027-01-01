import { useMemo } from "react"
import { useFeature } from "../../../app-mode"
import { turnOf } from "../../../ui/use-chat-look"
import { useHasRequests } from "../../../requests/ui/requests-context"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectSession, selectTranscript } from "../../adapters/store/selectors"
import { requestsView, servicesAt, type Companion } from "../../model/companion"
import { useOwnFolderHere } from "../use-keys-here"

export function useRequestsBeside(sessionId: string): Companion | undefined {
  const isOn = useFeature("api")
  const isHere = useOwnFolderHere(sessionId)
  const turn = useWorkspaceSelector((state) => turnOf(selectSession(state, sessionId)))
  const at = useWorkspaceSelector((state) =>
    servicesAt(selectTranscript(state, sessionId)?.companions),
  )
  const has = useHasRequests(isOn && isHere ? sessionId : undefined, {
    turn,
    servicesAt: at,
  })
  return useMemo(
    () => (has ? { appId: null, view: requestsView, title: "API" } : undefined),
    [has],
  )
}
