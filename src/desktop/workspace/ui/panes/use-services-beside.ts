import { useMemo } from "react"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectTranscript } from "../../adapters/store/selectors"
import { isServices, servicesView, type Companion } from "../../model/companion"
import { useOwnFolderHere } from "../use-keys-here"
import { useToolWay } from "../use-tools-here"

const nothingYet: Companion = { appId: null, view: servicesView, title: "Services" }

export function useServicesBeside(sessionId: string): Companion | undefined {
  const way = useToolWay(sessionId, "services")
  const isHere = useOwnFolderHere(sessionId)
  const all = useWorkspaceSelector(
    (state) => selectTranscript(state, sessionId)?.companions,
  )
  return useMemo(() => {
    if (way === "off") return undefined
    return all?.find(isServices) ?? (way === "always" && isHere ? nothingYet : undefined)
  }, [way, isHere, all])
}
