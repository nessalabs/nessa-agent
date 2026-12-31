import { useEffect, useRef, type KeyboardEvent } from "react"
import { ArrowUp, Mic } from "lucide-react"
import { Button } from "@nessa-ui/react/button"
import { composing } from "../../dom/composing"
import { SpeakButton } from "../../dictation/ui/speak-button"
import { useSpokenBox } from "../../dictation/ui/spoken-field"
import type { QuotedWords } from "./use-quoted-words"
import "./quote-pill.css"

const REPLY_WIDTH = 288

const FIELDS = "input, textarea, select, [contenteditable=''], [contenteditable='true']"

const isTyped = (event: globalThis.KeyboardEvent) =>
  event.key.length === 1 &&
  event.key !== " " &&
  !(event.metaKey || event.ctrlKey || event.altKey) &&
  !(event.target instanceof Element && event.target.closest(FIELDS))

export default function ReplyPill({ words }: { words: QuotedWords }) {
  const { place, comment, onCommentChange, onComposingChange, onDismiss, onSubmit } =
    words
  const field = useRef<HTMLInputElement>(null)
  const spoken = useSpokenBox({
    name: "a reply",
    text: comment,
    onText: onCommentChange,
    field,
  })
  useEffect(() => {
    const typed = (event: globalThis.KeyboardEvent) => {
      if (isTyped(event)) field.current?.focus({ preventScroll: true })
    }
    document.addEventListener("keydown", typed)
    return () => document.removeEventListener("keydown", typed)
  }, [])
  const pill = useRef<HTMLDivElement>(null)
  useEffect(() => {
    const transcript = pill.current?.offsetParent
    if (!transcript) return
    const watch = new ResizeObserver(() =>
      pill.current?.scrollIntoView({ block: "nearest" }),
    )
    watch.observe(transcript)
    return () => watch.disconnect()
  }, [])
  const said = comment.trim()
  const press = (event: KeyboardEvent) => {
    if (composing(event)) return
    if (event.key === "Escape") {
      event.preventDefault()
      onDismiss()
    } else if (event.key === "Enter" && event.target === field.current) {
      event.preventDefault()
      if (said && !event.repeat) onSubmit(said)
    }
  }
  return (
    <div
      ref={pill}
      role="group"
      aria-label="Reply to the selected words"
      className="nessa-quote-pill scroll-my-2 flex items-center gap-0.5 rounded-full bg-popover p-1 font-sans text-popover-foreground"
      data-quote-selection=""
      data-below={place.below || undefined}
      data-by-keyboard={words.byKeyboard || undefined}
      style={{ left: place.left, top: place.top, width: REPLY_WIDTH }}
      onKeyDown={press}
    >
      <input
        ref={field}
        type="text"
        aria-label="Write a reply"
        placeholder="Write a reply"
        value={spoken.shown}
        readOnly={spoken.isLive}
        onFocus={() => onComposingChange(true)}
        onChange={(event) => onCommentChange(event.target.value)}
        className="nessa-text-4 h-8 min-w-0 grow border-0 bg-transparent px-3 text-popover-foreground outline-none placeholder:text-muted-foreground"
      />
      <SpeakButton
        spoken={spoken}
        icon={<Mic aria-hidden="true" />}
        hint={(title) => ({ title })}
      />
      {said && !spoken.isLive ? (
        <Button
          size="icon-sm"
          className="rounded-full"
          aria-label="Send reply"
          title="Send reply"
          onClick={() => onSubmit(said)}
        >
          <ArrowUp aria-hidden="true" />
        </Button>
      ) : null}
    </div>
  )
}
