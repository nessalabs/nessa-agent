import {
  SelectionTooltip,
  SelectionTooltipCompose,
  SelectionTooltipComposeTrigger,
  SelectionTooltipLabel,
  SelectionTooltipPanel,
} from "@nessa-ui/react/selection-tooltip"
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
        value={comment}
        onValueChange={onCommentChange}
        onSubmit={onSubmit}
      />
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
