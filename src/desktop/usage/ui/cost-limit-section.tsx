import { Meter } from "@nessa-ui/react/meter"
import { limitDollars } from "../model/cost"
import {
  fullestOf,
  periodWords,
  shareText,
  spentShare,
  type CostLimit,
  type LimitScope,
} from "../model/limits"
import "../../teams/ui/teams.css"
import "./usage.css"

export function CostLimitSection({
  scope,
  name,
  limits,
  busy,
  onLimit,
}: {
  scope: LimitScope
  name: string
  limits: readonly CostLimit[]
  busy: boolean
  onLimit: (scope: LimitScope, anchor: HTMLElement) => void
}) {
  const limit = fullestOf(limits, scope)
  return (
    <div className="teams-section" data-usage-cost-limit="">
      <div className="teams-section-head">
        <h3>Cost limit</h3>
      </div>
      <div className="teams-card">
        <div className="teams-item">
          <span className="teams-row-text">
            <span className="teams-row-name" data-quiet={limit ? undefined : ""}>
              {limit
                ? `${limitDollars(limit.limitMicros)} ${periodWords[limit.period]}`
                : "None"}
            </span>
          </span>
          <span className="teams-row-side">
            {limit ? (
              <>
                <Meter
                  className="cost-limit-meter"
                  value={spentShare(limit)}
                  label={`Spent of the cost limit for ${name}`}
                />
                <span>{shareText(limit)}</span>
              </>
            ) : null}
            <button
              type="button"
              className="teams-text-button"
              disabled={busy}
              onClick={(event) => onLimit(scope, event.currentTarget)}
            >
              {limit ? "Change" : "Set"}
            </button>
          </span>
        </div>
      </div>
    </div>
  )
}
