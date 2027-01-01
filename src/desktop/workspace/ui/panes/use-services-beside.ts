import { useMemo } from "react"
import { turnOf } from "../../../ui/use-chat-look"
import { useHasFoundServers } from "../../../services/ui/use-found-servers"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectSession, selectTranscript } from "../../adapters/store/selectors"
import { isServices, servicesView, type Companion } from "../../model/companion"
import { useOwnFolderHere } from "../use-keys-here"
import { useToolWay } from "../use-tools-here"

const noneOfItsOwn: Companion = {
  appId: null,
  view: servicesView,
  title: "Services",
}

export function useServicesBeside(sessionId: string): Companion | undefined {
  const way = useToolWay(sessionId, "services")
  const isHere = useOwnFolderHere(sessionId)
  const turn = useWorkspaceSelector((state) => turnOf(selectSession(state, sessionId)))
  const all = useWorkspaceSelector(
    (state) => selectTranscript(state, sessionId)?.companions,
  )
  const own = useMemo(() => all?.find(isServices), [all])
  const looks = way === "helps" && isHere && !own
  const hasFound = useHasFoundServers(looks ? sessionId : undefined, turn)
  if (way === "off") return undefined
  return own ?? (isHere && (way === "always" || hasFound) ? noneOfItsOwn : undefined)
}
