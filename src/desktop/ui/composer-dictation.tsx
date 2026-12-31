import { useLayoutEffect, useRef, type Ref } from "react"
import { useNow } from "../../clock"
import { composerFieldAttribute } from "../model/composer-field"
import type { HeardWords } from "../../dictation/model/dictation"
import { Wave } from "../../dictation/ui/wave"
import { elapsedText } from "../model/elapsed"
import { spokenParts } from "../../dictation/model/spoken-words"
import { DesktopIcon } from "./icons"
import { ListeningBars } from "../../dictation/ui/listening-bars"
import { tooltip } from "./tooltip"
import "./composer-dictation.css"

export type ComposerDictation = {
  readonly press: (at: number) => void
  readonly cancel: () => void
  readonly undo: () => number | null
} & (
  | { readonly phase: "idle" | "asking" }
  | { readonly phase: "getting"; readonly progress: number }
  | {
      readonly phase: "elsewhere"
      readonly title: string
      readonly hears: boolean
      readonly goBack: () => void
    }
  | {
      readonly phase: "listening" | "finishing"
      readonly at: number
      readonly heard: HeardWords
      readonly startedAt: number
      readonly level: () => number
      readonly done: () => void
    }
)

export type LiveDictation = Extract<ComposerDictation, { readonly at: number }>

export function liveDictation(
  dictation: ComposerDictation | undefined,
): LiveDictation | undefined {
  return dictation && "at" in dictation ? dictation : undefined
}

function buttonFor(dictation: ComposerDictation): { label: string; tip: string } {
  switch (dictation.phase) {
    case "elsewhere": {
      const what = dictation.hears ? "Listening in" : "About to listen in"
      const label = `${what} ${dictation.title}. Go back`
      return { label, tip: label }
    }
    case "getting":
      return {
        label: "Stop getting speech ready",
        tip: "Getting speech ready, only this once",
      }
    case "asking":
      return { label: "Cancel speaking", tip: "Waiting for the microphone" }
    default:
      return { label: "Speak", tip: "Speak" }
  }
}

export function MicrophoneButton({
  dictation,
  caret,
}: {
  dictation: ComposerDictation
  caret: () => number
}) {
  const { label, tip } = buttonFor(dictation)
  const press = () => {
    if (dictation.phase === "elsewhere") dictation.goBack()
    else if (dictation.phase === "idle") dictation.press(caret())
    else dictation.cancel()
  }
  return (
    <button
      type="button"
      className="desktop-chip desktop-composer-companion desktop-composer-microphone"
      data-dictation={dictation.phase}
      aria-label={label}
      {...tooltip(tip, { side: "above" })}
      onClick={press}
    >
      {dictation.phase === "getting" ? (
        <svg className="desktop-composer-ring" viewBox="0 0 36 36" aria-hidden="true">
          <circle cx="18" cy="18" r="16" />
          <circle
            cx="18"
            cy="18"
            r="16"
            pathLength={100}
            strokeDashoffset={100 - dictation.progress * 100}
          />
        </svg>
      ) : null}
      {dictation.phase === "elsewhere" && dictation.hears ? (
        <ListeningBars />
      ) : (
        <DesktopIcon name="microphone" />
      )}
    </button>
  )
}

export function SpokenText({
  dictation,
  draft,
  ref,
}: {
  dictation: LiveDictation
  draft: string
  ref: Ref<HTMLDivElement>
}) {
  const { heard, at } = dictation
  const open = heard.open.trim()
  const settled = heard.settled.trim()
  const parts = spokenParts(draft, at, [settled, open].filter(Boolean).join(" "))
  const settledTo = open === "" ? parts.words.length : settled.length
  const spokenTo = useRef<HTMLSpanElement>(null)
  const showSpoken = () => {
    spokenTo.current?.scrollIntoView({ block: "nearest" })
  }
  useLayoutEffect(showSpoken, [parts.words])
  useLayoutEffect(() => {
    const box = spokenTo.current?.parentElement?.parentElement
    if (!box) return
    const observer = new ResizeObserver(showSpoken)
    observer.observe(box)
    return () => observer.disconnect()
  }, [])
  return (
    <div
      ref={ref}
      {...{ [composerFieldAttribute]: "" }}
      className="desktop-composer-heard"
      role="textbox"
      aria-label="Message, listening"
      aria-readonly="true"
      aria-multiline="true"
      tabIndex={0}
      onKeyDown={(event) => {
        if (event.key !== "Enter" || event.shiftKey) return
        event.preventDefault()
        if (!event.repeat) dictation.done()
      }}
    >
      {parts.before}
      {parts.words.slice(0, settledTo)}
      <span className="desktop-composer-open-words">{parts.words.slice(settledTo)}</span>
      {draft === "" && parts.words === "" ? (
        <span className="desktop-composer-heard-nothing">Listening…</span>
      ) : null}
      <span ref={spokenTo} className="desktop-composer-spoken-to" />
      {parts.after}
    </div>
  )
}

function SpeakingTime({ startedAt }: { startedAt: number }) {
  return (
    <span className="desktop-composer-speaking-time">
      {elapsedText(startedAt, useNow(250))}
    </span>
  )
}

export function ListeningRow({
  dictation,
  onPress,
}: {
  dictation: LiveDictation
  onPress: () => void
}) {
  const pressed = (act: () => void) => () => {
    onPress()
    act()
  }
  return (
    <>
      <button
        type="button"
        className="desktop-chip desktop-composer-companion desktop-composer-swapped"
        aria-label="Cancel"
        {...tooltip("Cancel", { shortcut: "esc", side: "above" })}
        onClick={pressed(dictation.cancel)}
      >
        <DesktopIcon name="close" />
      </button>
      <Wave level={dictation.level} className="desktop-composer-wave" />
      <SpeakingTime startedAt={dictation.startedAt} />
      <button
        type="button"
        className="desktop-send desktop-composer-swapped"
        aria-label="Done"
        {...tooltip("Done", { shortcut: "↩", side: "above" })}
        disabled={dictation.phase === "finishing"}
        onClick={pressed(dictation.done)}
      >
        <DesktopIcon name="check" />
      </button>
    </>
  )
}
