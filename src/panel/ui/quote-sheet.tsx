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
  onComment?: (comment: string) => boolean
  onRemove?: () => void
  onClose: () => void
  onReturnFocus: () => void
}) {
  const field = React.useRef<HTMLTextAreaElement>(null)
  const [isFull, setIsFull] = React.useState(false)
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
        <blockquote className="nessa-text-3 m-0 border-l-2 border-border pl-3 select-text whitespace-pre-wrap text-muted-foreground [overflow-wrap:anywhere]">
          {passage.quote}
        </blockquote>
        {onComment ? (
          <textarea
            ref={field}
            aria-label="Comment"
            placeholder="Add a comment…"
            rows={3}
            value={passage.comment}
            onChange={(event) => setIsFull(!onComment(event.target.value))}
            className="nessa-text-3 w-full shrink-0 resize-none rounded-xl border-0 bg-accent px-3 py-2 text-foreground outline-none placeholder:text-muted-foreground focus-visible:[outline-style:solid] focus-visible:outline-2 focus-visible:outline-ring"
          />
        ) : passage.comment ? (
          <p className="nessa-text-3 m-0 select-text whitespace-pre-wrap [overflow-wrap:anywhere]">
            {passage.comment}
          </p>
        ) : null}
        {isFull ? (
          <p role="status" className="nessa-text-2 m-0 text-muted-foreground">
            This message has no room for a longer comment.
          </p>
        ) : null}
        {onRemove ? (
          <Button
            variant="ghost"
            size="sm"
            className="-ml-2.5 self-start"
            onClick={onRemove}
          >
            <Trash2 aria-hidden="true" />
            Remove quote
          </Button>
        ) : null}
      </SheetBody>
    </Sheet>
  )
}
