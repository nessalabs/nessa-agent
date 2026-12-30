import {
  useCallback,
  useEffect,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  type KeyboardEvent,
  type RefObject,
} from "react"
import { composing } from "../../ui/composing"
import { caretAfterWords, spokenParts } from "../../workspace/model/spoken-words"
import { allWords } from "../model/dictation"
import { useComposerDictation, useWindowDictation } from "./dictation-context"

type Field = HTMLInputElement | HTMLTextAreaElement

export type SpokenMicrophone = {
  readonly press: () => void
} & (
  | { readonly phase: "idle" | "asking" | "listening" | "finishing" }
  | { readonly phase: "elsewhere"; readonly title: string }
)

export interface SpokenField {
  readonly shown: string
  readonly isLive: boolean
  readonly done: () => void
  readonly onKeyDown: (event: KeyboardEvent<HTMLElement>) => boolean
  readonly microphone: SpokenMicrophone | undefined
}

interface Speech {
  readonly phase: SpokenMicrophone["phase"]
  readonly title: string
  readonly at: number
  readonly heard: string
  readonly press: (at: number) => void
  readonly done: () => void
  readonly cancel: () => void
  readonly undo: () => number | null
}

const caretIn = (field: Field | null, text: string) =>
  field && field === field.ownerDocument.activeElement
    ? (field.selectionStart ?? text.length)
    : text.length

function showEnd(field: Field, at: number): void {
  field.setSelectionRange(at, at)
  if (field instanceof HTMLTextAreaElement) {
    if (at === field.value.length) field.scrollTop = field.scrollHeight
  } else if (at === field.value.length) field.scrollLeft = field.scrollWidth
}

function useSpeechIn(
  speech: Speech | undefined,
  text: string,
  field: RefObject<Field | null>,
): SpokenField {
  const phase = speech?.phase
  const isLive = phase === "listening" || phase === "finishing"
  const { before, words, after } = spokenParts(
    text,
    isLive && speech ? speech.at : text.length,
    isLive && speech ? speech.heard : "",
  )
  const shown = isLive ? `${before}${words}${after}` : text
  const spokenTo = before.length + words.length
  const last = useRef<{ readonly text: string; readonly at: number } | null>(null)
  const at = speech?.at ?? 0
  useLayoutEffect(() => {
    const box = field.current
    if (isLive) {
      last.current = { text, at }
      if (box) showEnd(box, spokenTo)
      return
    }
    const was = last.current
    last.current = null
    if (!was || !box) return
    const active = box.ownerDocument.activeElement
    const isOurs = active === box || active === box.ownerDocument.body || active === null
    if (isOurs) {
      box.focus({ preventScroll: true })
      showEnd(box, caretAfterWords(was.text, was.at, text))
    }
  }, [isLive, text, at, spokenTo, field])
  const press = () => {
    if (!speech) return
    if (phase === "idle") speech.press(caretIn(field.current, text))
    else if (phase === "asking") speech.cancel()
    else if (phase === "listening") speech.done()
    field.current?.focus({ preventScroll: true })
  }
  const onKeyDown = (event: KeyboardEvent<HTMLElement>): boolean => {
    if (!speech || composing(event)) return false
    const isWaiting = isLive || phase === "asking"
    const isUndo =
      event.key === "z" && (event.metaKey || event.ctrlKey) && !event.shiftKey
    if (event.key === "Escape" && isWaiting) speech.cancel()
    else if (event.key === "Enter" && isLive && !event.shiftKey) {
      if (!event.repeat) speech.done()
    } else if (isUndo && !isLive) {
      const undoneAt = speech.undo()
      if (undoneAt === null) return false
      last.current = { text, at: undoneAt }
    } else return false
    event.preventDefault()
    event.stopPropagation()
    return true
  }
  const microphone = ((): SpokenMicrophone | undefined => {
    if (!speech) return undefined
    return speech.phase === "elsewhere"
      ? { phase: "elsewhere", title: speech.title, press }
      : { phase: speech.phase, press }
  })()
  return { shown, isLive, done: () => speech?.done(), onKeyDown, microphone }
}

export function useSpokenBox({
  name,
  text,
  onText,
  field,
  isOpen = true,
}: {
  name: string
  text: string
  onText: (text: string) => void
  field: RefObject<Field | null>
  isOpen?: boolean
}): SpokenField {
  const id = `box:${useId()}`
  const dictation = useWindowDictation()
  const { controller, boxes, snapshot, titleOf } = dictation ?? {}
  const latest = useRef({ text, onText })
  latest.current = { text, onText }
  useEffect(() => {
    if (!controller || !boxes || !isOpen) return
    const close = boxes.open(id, {
      name,
      text: () => latest.current.text,
      write: (next) => latest.current.onText(next),
      show: () => field.current?.focus(),
    })
    return () => {
      controller.leave(id)
      close()
    }
  }, [controller, boxes, isOpen, id, name, field])
  const speakingIn = snapshot?.sessionId ?? null
  const isHere = speakingIn === id
  const speech = useMemo((): Speech | undefined => {
    if (!controller || !boxes || !snapshot || !titleOf || !isOpen) return undefined
    const { phase, heard, model } = snapshot
    if (!isHere && model?.kind !== "ready") return undefined
    const isElsewhere = speakingIn !== null && !isHere
    return {
      phase: isElsewhere ? "elsewhere" : phase === "getting" ? "asking" : phase,
      title: (isElsewhere && titleOf(speakingIn)?.trim()) || "a new chat",
      at: boxes.wordsAt(id),
      heard: allWords(heard),
      press: (at) => controller.press(id, at),
      done: () => controller.done(),
      cancel: () => controller.cancel(),
      undo: () => boxes.undo(id),
    }
  }, [controller, boxes, snapshot, isOpen, speakingIn, isHere, titleOf, id])
  return useSpeechIn(speech, text, field)
}

export function useSpokenReply(
  sessionId: string,
  text: string,
  field: RefObject<Field | null>,
): SpokenField {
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
