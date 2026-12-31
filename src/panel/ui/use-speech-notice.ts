import { useSyncExternalStore } from "react"
import type { SpeechNotices } from "../application/speech-notices"

const never = () => () => {}
const nothing = () => null

export function useSpeechNotice(notices: SpeechNotices | undefined) {
  const notice = useSyncExternalStore(
    notices?.subscribe ?? never,
    notices?.current ?? nothing,
  )
  return { notice, dismiss: () => notices?.dismiss() }
}
