import { useId, useState } from "react"
import { ChevronDown } from "lucide-react"
import type { DashboardSource, RefreshPeriod } from "../../../model/dashboard/dashboard"
import { formatValue } from "../../../model/dashboard/evaluate"

export type ScriptState =
  { readonly kind: "running" } | { readonly kind: "failed"; readonly message: string }

export type ScriptStates = Readonly<Record<string, ScriptState>>

const periodWords: Record<RefreshPeriod, string> = {
  hour: "Every hour",
  day: "Every day",
  week: "Every week",
}

const at = new Intl.DateTimeFormat("en", {
  day: "numeric",
  month: "short",
  hour: "numeric",
  minute: "2-digit",
  timeZone: "UTC",
  timeZoneName: "short",
})

export function pulledText(source: DashboardSource): string | undefined {
  const time = source.pulledAt === undefined ? Number.NaN : Date.parse(source.pulledAt)
  return Number.isFinite(time) ? at.format(new Date(time)) : undefined
}

export function scriptStateOf(
  states: ScriptStates | undefined,
  source: string,
): ScriptState | undefined {
  return states && Object.hasOwn(states, source) ? states[source] : undefined
}

function stateWords(state: ScriptState): string {
  switch (state.kind) {
    case "running":
      return "Running now"
    case "failed":
      return `Last run failed: ${state.message}`
  }
}

export function SourceFacts({
  source,
  state,
}: {
  source: DashboardSource
  state: ScriptState | undefined
}) {
  const pulled = pulledText(source)
  const script = source.script
  const cadence = script
    ? script.every === undefined
      ? "Ran once"
      : periodWords[script.every]
    : "Does not refresh"
  return (
    <dl className="dashboard-source-facts">
      <div>
        <dt>Data</dt>
        <dd>
          <span>{source.name}</span>
          <span className="dashboard-trace-muted">
            <code>{source.file}</code>
            {` · ${formatValue(source.rows.length, "number")} rows`}
          </span>
        </dd>
      </div>
      <div>
        <dt>Pulled by</dt>
        <dd>
          {script ? (
            <code className="dashboard-trace-command">{script.command}</code>
          ) : (
            <span>No script</span>
          )}
          <span className="dashboard-trace-muted">
            {pulled === undefined ? cadence : `${cadence} · last ${pulled}`}
          </span>
          {state ? (
            <span className="dashboard-source-state" data-script-state={state.kind}>
              <span className="dashboard-source-dot" aria-hidden="true" />
              {stateWords(state)}
            </span>
          ) : null}
        </dd>
      </div>
    </dl>
  )
}

export function DashboardSourceNote({
  sources,
  states,
  editedBy,
}: {
  sources: readonly DashboardSource[]
  states: ScriptStates | undefined
  editedBy: string | undefined
}) {
  const [open, setOpen] = useState(false)
  const id = useId()
  return (
    <section className="dashboard-foot" data-dashboard-source="">
      <button
        type="button"
        className="artifact-text-button dashboard-foot-toggle"
        aria-expanded={open}
        aria-controls={open ? id : undefined}
        onClick={() => setOpen(!open)}
      >
        Source
        <ChevronDown aria-hidden="true" data-open={open ? "" : undefined} />
      </button>
      {open ? (
        <div className="dashboard-foot-note" id={id}>
          {sources.map((source) => (
            <SourceFacts
              key={source.id}
              source={source}
              state={scriptStateOf(states, source.id)}
            />
          ))}
          <dl className="dashboard-source-facts">
            <div>
              <dt>Edited by</dt>
              <dd>{editedBy ?? "The chat that made it"}</dd>
            </div>
          </dl>
        </div>
      ) : null}
    </section>
  )
}
