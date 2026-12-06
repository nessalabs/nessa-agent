import { Meter } from "@nessa-ui/react/meter"
import { PersonMark, ReadFailure, TeamMark, type Shown } from "../../teams"
import { ChoiceMenu } from "../../ui/choice-menu"
import { DesktopIcon } from "../../ui/icons"
import { tooltip } from "../../ui/tooltip"
import { dollars, limitDollars } from "../model/cost"
import {
  fullestOf,
  shareText,
  spentShare,
  type CostLimit,
  type LimitScope,
} from "../model/limits"
import {
  barShares,
  type DayCost,
  type UsageCounts,
  type UsageGrouping,
} from "../model/usage-summary"
import { dayLabel, usageWindows, type UsageWindowId } from "../model/usage-window"
import { LimitCell } from "./limit-cell"
import { unreadText } from "./refusal-text"
import "../../teams/ui/teams.css"
import "./usage.css"

export interface UsageViewRow extends UsageCounts {
  readonly key: string
  readonly kind: "team" | "person"
  readonly id: string
  readonly name: string
  readonly you?: boolean
  readonly limitScope?: LimitScope
  readonly opens?: boolean
}

export interface UsageViewSummary {
  readonly total: UsageCounts
  readonly rows: readonly UsageViewRow[]
  readonly unattributedMicros?: number
  readonly complete: boolean
}

export interface UsageReadFailure {
  readonly what: "usage" | "limits"
  readonly error: unknown
  readonly retry: () => void
}

const groupings: readonly { readonly id: UsageGrouping; readonly label: string }[] = [
  { id: "team", label: "Teams" },
  { id: "person", label: "People" },
]

const counts = new Intl.NumberFormat("en-US")

export function UsageView({
  window: windowId,
  onWindow,
  grouping,
  onGrouping,
  team,
  onOpenTeam,
  scope,
  scopeName,
  today,
  summary,
  days,
  limits,
  busy,
  failure,
  onLimit,
}: {
  window: UsageWindowId
  onWindow: (next: UsageWindowId) => void
  grouping: UsageGrouping
  onGrouping: (next: UsageGrouping) => void
  team: { readonly id: string; readonly name: string } | undefined
  onOpenTeam: (teamId: string | undefined) => void
  scope: LimitScope
  scopeName: string
  today: string
  summary: Shown<UsageViewSummary>
  days: Shown<readonly DayCost[]>
  limits: readonly CostLimit[] | undefined
  busy: boolean
  failure: UsageReadFailure | undefined
  onLimit: (scope: LimitScope, anchor: HTMLElement) => void
}) {
  const read = summary.kind === "read" ? summary.value : undefined
  const cap = limits ? fullestOf(limits, scope) : undefined
  const listedDays = days.kind === "read" ? days.value : []
  const shares = barShares(listedDays)
  const lastDay = listedDays.at(-1)
  return (
    <div className="teams-page usage" data-usage="" data-usage-team={team?.id ?? ""}>
      {team ? (
        <header className="teams-head">
          <nav className="teams-crumb" aria-label="Where this usage sits">
            <button type="button" onClick={() => onOpenTeam(undefined)}>
              Usage
            </button>
            <span className="teams-crumb-step" data-here="">
              <DesktopIcon name="chevronRight" />
              <h2 className="teams-title">{team.name}</h2>
            </span>
          </nav>
        </header>
      ) : null}
      <div className="usage-head">
        <ChoiceMenu
          tone="quiet"
          label="Period"
          value={windowId}
          options={usageWindows}
          onChange={onWindow}
          data-usage-window=""
        />
        <p className="usage-total" data-usage-total="" role="status">
          {read ? dollars(read.total.costMicros) : " "}
        </p>
      </div>
      <div className="usage-cap">
        {cap ? (
          <Meter
            className="usage-cap-meter"
            value={spentShare(cap)}
            label={`Spent of the cost limit for ${scopeName}`}
          />
        ) : null}
        <button
          type="button"
          className="usage-cap-button"
          data-usage-cap=""
          data-unread={limits ? undefined : ""}
          disabled={busy || !limits}
          onClick={(event) => onLimit(scope, event.currentTarget)}
        >
          {cap ? `${shareText(cap)} of ${limitDollars(cap.limitMicros)}` : "Set limit"}
        </button>
      </div>
      {windowId === "today" ? null : (
        <div className="usage-days">
          <div className="usage-bars" role="img" aria-label="Cost for each day">
            {listedDays.map((each, at) => (
              <span
                key={each.day}
                className="usage-bar"
                data-now={each.day === today ? "" : undefined}
                data-empty={each.costMicros === undefined ? "" : undefined}
                style={{ blockSize: `${Math.round((shares[at] ?? 0) * 100)}%` }}
                {...(each.costMicros === undefined
                  ? {}
                  : tooltip(`${dayLabel(each.day)} · ${dollars(each.costMicros)}`, {
                      side: "above",
                    }))}
              />
            ))}
          </div>
          <div className="usage-axis" aria-hidden="true">
            <span>{listedDays[0] ? dayLabel(listedDays[0].day) : " "}</span>
            <span>{lastDay && listedDays.length > 1 ? dayLabel(lastDay.day) : null}</span>
          </div>
        </div>
      )}
      <dl className="usage-stats">
        <Stat value={read?.total.chats} label="Chats started" />
        <Stat value={read?.total.created} label="Tasks created" />
        <Stat value={read?.total.closed} label="Tasks closed" />
      </dl>

      <div className="teams-section">
        <div className="teams-section-head">
          {team ? (
            <h3>People</h3>
          ) : (
            <ChoiceMenu
              tone="quiet"
              label="Group by"
              value={grouping}
              options={groupings}
              onChange={onGrouping}
              data-usage-grouping=""
            />
          )}
        </div>
        <div className="teams-card usage-table" role="table" aria-label="Usage">
          <div className="usage-row usage-columns" role="row">
            <span role="columnheader" aria-label="Name" />
            <span role="columnheader">Cost</span>
            <span role="columnheader">Chats</span>
            <span role="columnheader">Created</span>
            <span role="columnheader">Closed</span>
            <span role="columnheader">Limit</span>
            <span role="columnheader" aria-hidden="true" />
          </div>
          {failure ? (
            <ReadFailure text={unreadText(failure)} retry={failure.retry} />
          ) : null}
          {read && read.rows.length === 0 ? (
            <p className="teams-empty">Nothing yet</p>
          ) : null}
          {read?.rows.map((row) => (
            <div
              key={row.key}
              className="usage-row"
              role="row"
              data-usage-row={row.id}
              data-opens={row.opens ? "" : undefined}
            >
              {row.opens ? (
                <button
                  type="button"
                  className="usage-row-open"
                  aria-label={`Open ${row.name}`}
                  onClick={() => onOpenTeam(row.id)}
                />
              ) : null}
              <span className="usage-name" role="cell">
                {row.kind === "team" ? (
                  <TeamMark name={row.name} />
                ) : (
                  <PersonMark id={row.id} name={row.name} />
                )}
                <span className="teams-row-name">
                  {row.name}
                  {row.you ? <span className="teams-quiet"> (you)</span> : null}
                </span>
              </span>
              <span className="usage-number" data-cost="" role="cell">
                {dollars(row.costMicros)}
              </span>
              <span className="usage-number" role="cell">
                {counts.format(row.chats)}
              </span>
              <span className="usage-number" role="cell">
                {counts.format(row.created)}
              </span>
              <span className="usage-number" role="cell">
                {counts.format(row.closed)}
              </span>
              <span className="cost-limit-cell" role="cell">
                <RowLimit row={row} limits={limits} busy={busy} onLimit={onLimit} />
              </span>
              <span className="usage-go" role="cell" aria-hidden="true">
                {row.opens ? (
                  <DesktopIcon name="chevronRight" className="teams-chevron" />
                ) : null}
              </span>
            </div>
          ))}
          {read?.unattributedMicros ? (
            <div className="usage-row" role="row" data-usage-row="">
              <span className="usage-name teams-quiet" role="cell">
                No team
              </span>
              <span className="usage-number" role="cell">
                {dollars(read.unattributedMicros)}
              </span>
              <span role="cell" />
              <span role="cell" />
              <span role="cell" />
              <span role="cell" />
              <span role="cell" />
            </div>
          ) : null}
          {read && !read.complete ? (
            <p className="teams-empty">
              Showing the first {counts.format(read.rows.length)}.
            </p>
          ) : null}
        </div>
      </div>
    </div>
  )
}

function RowLimit({
  row,
  limits,
  busy,
  onLimit,
}: {
  row: UsageViewRow
  limits: readonly CostLimit[] | undefined
  busy: boolean
  onLimit: (scope: LimitScope, anchor: HTMLElement) => void
}) {
  const scope = row.limitScope
  if (!scope || !limits) return null
  return (
    <LimitCell
      limit={fullestOf(limits, scope)}
      name={row.name}
      disabled={busy}
      onOpen={(anchor) => onLimit(scope, anchor)}
    />
  )
}

function Stat({ value, label }: { value: number | undefined; label: string }) {
  return (
    <div className="usage-stat">
      <dd>{value === undefined ? " " : counts.format(value)}</dd>
      <dt>{label}</dt>
    </div>
  )
}
