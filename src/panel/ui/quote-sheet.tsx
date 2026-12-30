import * as React from "react"
import { Trash2 } from "lucide-react"
import { Button } from "@nessa-ui/react/button"
import {
  Sheet,
  SheetAction,
  SheetBody,
  SheetExpand,
  SheetHandle,
  SheetHeader,
  SheetTitle,
} from "@nessa-ui/react/sheet"
import type { QuotedPassage } from "../../conversation"

export function QuoteSheet({
  passage,
  onComment,
  onRemove,
  onClose,
  onReturnFocus,
}: {
  passage: QuotedPassage
  onComment?: (comment: string) => void
  onRemove?: () => void
  onClose: () => void
  onReturnFocus: () => void
}) {
  const field = React.useRef<HTMLTextAreaElement>(null)
  React.useEffect(() => {
    const typed = field.current
    typed?.focus({ preventScroll: true })
    typed?.setSelectionRange(typed.value.length, typed.value.length)
  }, [])
  return (
    <Sheet
      className="nessa-detail-sheet"
      label="Quote"
      onClose={onClose}
      onReturnFocus={onReturnFocus}
    >
      <SheetHandle />
      <SheetHeader>
        <SheetExpand />
        <SheetTitle>Quote</SheetTitle>
        <SheetAction>Done</SheetAction>
      </SheetHeader>
      <SheetBody>
        <blockquote className="m-0 border-l-2 border-border pl-3 select-text whitespace-pre-wrap text-muted-foreground [overflow-wrap:anywhere]">
          {passage.quote}
        </blockquote>
        {onComment ? (
          <textarea
            ref={field}
            aria-label="Comment"
            placeholder="Add a comment…"
            rows={3}
            value={passage.comment}
            onChange={(event) => onComment(event.target.value)}
            className="mt-3 w-full resize-none rounded-xl border-0 bg-accent px-3 py-2 text-foreground outline-none placeholder:text-muted-foreground"
          />
        ) : passage.comment ? (
          <p className="mt-3 select-text whitespace-pre-wrap [overflow-wrap:anywhere]">
            {passage.comment}
          </p>
        ) : null}
        {onRemove ? (
          <Button variant="ghost" size="sm" className="mt-2 -ml-2" onClick={onRemove}>
            <Trash2 aria-hidden="true" />
            Remove quote
          </Button>
        ) : null}
      </SheetBody>
    </Sheet>
  )
}
