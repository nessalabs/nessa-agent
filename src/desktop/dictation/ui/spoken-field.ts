import { useCallback, useMemo, type RefObject } from "react"
import { allWords } from "../../../dictation/model/dictation"
import { useWindowDictation } from "../../../dictation/ui/dictation-context"
import {
  useSpeechIn,
  useSpokenBox as useBox,
  type Field,
  type Speech,
  type SpokenBoxOptions,
  type SpokenField,
} from "../../../dictation/ui/spoken-field"
import { useFieldKeptClear } from "../../ui/clear-places"
import { useComposerDictation } from "./composer-dictation"

export function useSpokenBox(options: SpokenBoxOptions): SpokenField {
  useFieldKeptClear(options.field)
  return useBox(options)
}

export function useSpokenReply(
  sessionId: string,
  text: string,
  field: RefObject<Field | null>,
): SpokenField {
  useFieldKeptClear(field)
  const dictation = useComposerDictation(sessionId)
  const isReady = useWindowDictation()?.snapshot.model?.kind === "ready"
  const none = useCallback(() => {}, [])
  const speech = useMemo((): Speech | undefined => {
    if (!dictation || dictation.phase === "getting") return undefined
    if (!isReady && !("at" in dictation)) return undefined
    const live = "at" in dictation ? dictation : undefined
    return {
      phase: dictation.phase,
      title: dictation.phase === "elsewhere" ? dictation.title : "",
      at: live?.at ?? 0,
      heard: live ? allWords(live.heard) : "",
      press: dictation.press,
      done: live?.done ?? none,
      cancel: dictation.cancel,
      undo: dictation.undo,
    }
  }, [dictation, isReady, none])
  return useSpeechIn(speech, text, field)
}
