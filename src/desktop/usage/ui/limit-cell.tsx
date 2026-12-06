import { Meter } from "@nessa-ui/react/meter"
import { shareText, spentShare, type CostLimit } from "../model/limits"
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
      {limit ? (
        <>
          <Meter
            className="cost-limit-meter"
            value={spentShare(limit)}
            label="Spent of the limit"
            aria-hidden="true"
          />
          <span>{shareText(limit)}</span>
        </>
      ) : (
        <span>Set limit</span>
      )}
    </button>
  )
}
