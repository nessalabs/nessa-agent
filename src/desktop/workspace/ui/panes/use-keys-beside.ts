import { useMemo } from "react"
import { useFeature } from "../../../app-mode"
import { keysOfChat, keysStatus, useChatKeys } from "../../../secrets"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectTranscript } from "../../adapters/store/selectors"
import { keysView, type Companion } from "../../model/companion"
import { viewsShown } from "../../model/transcript"
import { useKeysHere } from "../use-keys-here"

export function useKeysBeside(sessionId: string): Companion | undefined {
  const isOn = useFeature("keys")
  const isHere = useKeysHere(sessionId)
  const shows = isOn && isHere
  const { saved } = useChatKeys(shows ? sessionId : undefined)
  const messages = useWorkspaceSelector(
    (state) => selectTranscript(state, sessionId)?.messages,
  )
  return useMemo(() => {
    if (!shows) return undefined
    const keys = keysOfChat(saved, viewsShown(messages ?? []))
    if (keys.asked.length + keys.has.length === 0) return undefined
    const status = keysStatus(keys)
    return {
      appId: null,
      view: keysView,
      title: "Keys",
      ...(status ? { status } : {}),
    }
  }, [shows, saved, messages])
}
