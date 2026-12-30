import { useRef } from "react"
import {
  SelectionTooltip,
  SelectionTooltipCompose,
  SelectionTooltipComposeTrigger,
  SelectionTooltipLabel,
  SelectionTooltipPanel,
} from "@nessa-ui/react/selection-tooltip"
import { SpeakButton, useSpokenBox } from "../../../dictation"
import { DesktopIcon } from "../../../ui/icons"
import {
  QUOTED_SELECTION_LIMITS,
  type QuotedSelectionRefusal,
} from "../../model/quoted-selections"
import "./quote-selection.css"

export interface QuoteSelectionPillProps {
  readonly left: number
  readonly top: number
  readonly below: boolean
  readonly composing: boolean
  readonly onComposingChange: (composing: boolean) => void
  readonly comment: string
  readonly onCommentChange: (comment: string) => void
  readonly refused: QuotedSelectionRefusal | null
  readonly onSubmit: (comment: string) => void
  readonly onDismiss: () => void
}

export default function QuoteSelectionPill({
  left,
  top,
  below,
  composing,
  onComposingChange,
  comment,
  onCommentChange,
  refused,
  onSubmit,
  onDismiss,
}: QuoteSelectionPillProps) {
  const field = useRef<HTMLInputElement>(null)
  const spoken = useSpokenBox({
    name: "a comment",
    text: comment,
    onText: onCommentChange,
    field,
    isOpen: composing,
  })
  return (
    <SelectionTooltip
      className="workspace-quote-selection"
      data-quote-selection=""
      data-below={below || undefined}
      side={below ? "bottom" : "top"}
      style={{ left, top }}
      aria-label="Selected words"
      composing={composing}
      onComposingChange={onComposingChange}
      onKeyDown={(event) => {
        if (event.key !== "Escape" || composing) return
        event.preventDefault()
        onDismiss()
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
          if (!spoken.isLive) onCommentChange(typed)
        }}
        onKeyDownCapture={(event) => {
          if (event.target === field.current) spoken.onKeyDown(event)
        }}
        onSubmit={(words) => (spoken.isLive ? spoken.done() : onSubmit(words))}
      >
        <SpeakButton spoken={spoken} />
      </SelectionTooltipCompose>
      {refused === "too-many" || refused === "too-long" ? (
        <SelectionTooltipPanel className="workspace-quote-selection-note" role="status">
          {refused === "too-many"
            ? `A message can carry ${QUOTED_SELECTION_LIMITS.quotes} quotes.`
            : "This message has no room for another quote."}
        </SelectionTooltipPanel>
      ) : null}
    </SelectionTooltip>
  )
}
