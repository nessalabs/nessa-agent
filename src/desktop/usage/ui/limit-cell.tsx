import { shareText, type CostLimit } from "../model/limits"
import "./usage.css"

export function LimitCell({
  limit,
  name,
  disabled,
  onOpen,
}: {
  limit: CostLimit | undefined
  name: string
  disabled?: boolean
  onOpen: (anchor: HTMLElement) => void
}) {
  return (
    <button
      type="button"
      className="cost-limit"
      data-cost-limit={limit ? "set" : "none"}
      aria-label={
        limit
          ? `Cost limit for ${name}: ${shareText(limit)}`
          : `Set a cost limit for ${name}`
      }
      disabled={disabled}
      onClick={(event) => onOpen(event.currentTarget)}
    >
      {limit ? shareText(limit) : "Set limit"}
    </button>
  )
}
