import { Quote, X } from "lucide-react"
import { ChatAttachmentTile } from "@nessa-ui/react/chat-bubbles"
import type { QuotePart } from "../../conversation"
import { cornerButton } from "./attachment-tile"

export function QuoteTile({
  quote,
  onOpen,
  onRemove,
}: {
  quote: QuotePart
  onOpen: () => void
  onRemove: () => void
}) {
  const label = quote.comment.trim() || quote.quote
  return (
    <span className="relative m-1 inline-flex" data-quote-tile="">
      <ChatAttachmentTile
        label={label}
        aria-label={`Open quote: ${label}`}
        icon={<Quote />}
        onOpen={onOpen}
        className="w-32"
      />
      <button
        type="button"
        aria-label={`Remove quote: ${label}`}
        title="Remove quote"
        onClick={onRemove}
        className={`${cornerButton} -right-1.5 -top-1.5`}
      >
        <X aria-hidden="true" />
      </button>
    </span>
  )
}
