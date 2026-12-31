import { useRef, type CSSProperties } from "react"
import {
  SelectionTooltip,
  SelectionTooltipCompose,
  SelectionTooltipComposeTrigger,
  SelectionTooltipLabel,
  SelectionTooltipPanel,
} from "@nessa-ui/react/selection-tooltip"
import { QUOTED_SELECTION_LIMITS, type QuotedWords } from "../../../../conversation"
import "../../../../conversation/ui/quote-pill.css"
import { SpeakButton, useSpokenBox } from "../../../dictation"
import { DesktopIcon } from "../../../ui/icons"

export default function QuoteSelectionPill({ words }: { words: QuotedWords }) {
  const { place, composing, refused } = words
  const field = useRef<HTMLInputElement>(null)
  const spoken = useSpokenBox({
    name: "a comment",
    text: words.comment,
    onText: words.onCommentChange,
    field,
    isOpen: composing,
  })
  const { isLive } = spoken
  return (
    <SelectionTooltip
      className="nessa-quote-pill"
      data-quote-selection=""
      data-below={place.below || undefined}
      data-by-keyboard={words.byKeyboard || undefined}
      side={place.below ? "bottom" : "top"}
      style={
        {
          left: place.left,
          top: place.top,
          "--quote-lean": `${place.lean}px`,
        } as CSSProperties
      }
      aria-label="Selected words"
      composing={composing}
      onComposingChange={words.onComposingChange}
      onKeyDown={(event) => {
        if (event.key !== "Escape" || composing) return
        event.preventDefault()
        words.onDismiss()
      }}
    >
      <SelectionTooltipComposeTrigger aria-label="Comment">
        <DesktopIcon name="comment" aria-hidden="true" />
        <SelectionTooltipLabel>Comment</SelectionTooltipLabel>
      </SelectionTooltipComposeTrigger>
      <SelectionTooltipCompose
        aria-label="Comment on the selection"
        placeholder="Add a comment…"
        submitLabel="Add to message"
        ref={(compose) => {
          field.current = compose?.querySelector("input") ?? null
        }}
        value={spoken.shown}
        onValueChange={(typed) => {
          if (!isLive) words.onCommentChange(typed)
        }}
        data-speaking={isLive || undefined}
        onSubmit={(said) => (isLive ? spoken.done() : words.onSubmit(said))}
      >
        <SpeakButton spoken={spoken} />
      </SelectionTooltipCompose>
      {refused === "too-many" || refused === "too-long" ? (
        <SelectionTooltipPanel className="nessa-quote-pill-note" role="status">
          {refused === "too-many"
            ? `A message can carry ${QUOTED_SELECTION_LIMITS.quotes} quotes.`
            : "This message has no room for another quote."}
        </SelectionTooltipPanel>
      ) : null}
    </SelectionTooltip>
  )
}
