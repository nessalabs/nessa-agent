import { useMemo } from "react"
import { useFeature } from "../../../app-mode"
import { turnOf } from "../../../ui/use-chat-look"
import { useHasFoundServers } from "../../../services/ui/use-found-servers"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectSession, selectTranscript } from "../../adapters/store/selectors"
import { isServices, servicesView, type Companion } from "../../model/companion"
import { useOwnFolderHere } from "../use-keys-here"

export function useServicesBeside(sessionId: string): Companion | undefined {
  const isOn = useFeature("services")
  const isHere = useOwnFolderHere(sessionId)
  const turn = useWorkspaceSelector((state) => turnOf(selectSession(state, sessionId)))
  const hasOwn = useWorkspaceSelector(
    (state) => selectTranscript(state, sessionId)?.companions?.some(isServices) ?? false,
  )
  const looks = isOn && isHere && !hasOwn
  const has = useHasFoundServers(looks ? sessionId : undefined, turn)
  return useMemo(
    () => (has ? { appId: null, view: servicesView, title: "Services" } : undefined),
    [has],
  )
}
