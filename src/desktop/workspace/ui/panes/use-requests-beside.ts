import { useMemo } from "react"
import { turnOf } from "../../../ui/use-chat-look"
import { useHasRequests } from "../../../requests/ui/requests-context"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectSession, selectTranscript } from "../../adapters/store/selectors"
import { requestsView, servicesAt, type Companion } from "../../model/companion"
import { useOwnFolderHere } from "../use-keys-here"
import { useToolWay } from "../use-tools-here"

export function useRequestsBeside(sessionId: string): Companion | undefined {
  const way = useToolWay(sessionId, "api")
  const isHere = useOwnFolderHere(sessionId)
  const turn = useWorkspaceSelector((state) => turnOf(selectSession(state, sessionId)))
  const at = useWorkspaceSelector((state) =>
    servicesAt(selectTranscript(state, sessionId)?.companions),
  )
  const has = useHasRequests(way === "helps" && isHere ? sessionId : undefined, {
    turn,
    servicesAt: at,
  })
  const shows = has || (way === "always" && isHere)
  return useMemo(
    () => (shows ? { appId: null, view: requestsView, title: "API" } : undefined),
    [shows],
  )
}
