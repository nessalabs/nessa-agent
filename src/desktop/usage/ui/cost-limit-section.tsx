import { ReadFailure } from "../../teams"
import { limitDollars } from "../model/cost"
import {
  fullestOf,
  periodWords,
  shareText,
  type CostLimit,
  type LimitScope,
} from "../model/limits"
import { usageRefusalText } from "./refusal-text"
import type { UsageReadFailure } from "./usage-view"
import "../../teams/ui/teams.css"
import "./usage.css"

export function CostLimitSection({
  scope,
  name,
  limits,
  busy,
  failure,
  onLimit,
}: {
  scope: LimitScope
  name: string
  limits: readonly CostLimit[]
  busy: boolean
  failure?: UsageReadFailure | undefined
  onLimit: (scope: LimitScope, anchor: HTMLElement) => void
}) {
  const limit = fullestOf(limits, scope)
  return (
    <div className="teams-section" data-usage-cost-limit="">
      <div className="teams-section-head">
        <h3>Cost limit</h3>
      </div>
      <div className="teams-card">
        {failure ? (
          <ReadFailure text={usageRefusalText(failure.error)} retry={failure.retry} />
        ) : (
          <div className="teams-item">
            <span className="teams-row-text">
              <span className="teams-row-name" data-quiet={limit ? undefined : ""}>
                {limit
                  ? `${limitDollars(limit.limitMicros)} ${periodWords[limit.period]}`
                  : "None"}
              </span>
            </span>
            <span className="teams-row-side">
              {limit ? <span>{shareText(limit)}</span> : null}
              <button
                type="button"
                className="teams-text-button"
                aria-label={`${limit ? "Change" : "Set"} the cost limit for ${name}`}
                disabled={busy}
                onClick={(event) => onLimit(scope, event.currentTarget)}
              >
                {limit ? "Change" : "Set"}
              </button>
            </span>
          </div>
        )}
      </div>
    </div>
  )
}
