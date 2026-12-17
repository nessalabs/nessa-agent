import { useState } from "react"
import { ChevronDown } from "lucide-react"
import type {
  DashboardSource,
  RefreshPeriod,
  SourceScript,
} from "../../../model/dashboard/dashboard"

export type ScriptState =
  | { readonly kind: "scheduled" }
  | { readonly kind: "running" }
  | { readonly kind: "failed"; readonly message: string }

export type ScriptStates = Readonly<Record<string, ScriptState>>

const hour = 3_600_000

const periodLength: Record<RefreshPeriod, number> = {
  hour,
  day: 24 * hour,
  week: 7 * 24 * hour,
}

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

function pulledTime(source: DashboardSource): number | undefined {
  const time = source.pulledAt === undefined ? Number.NaN : Date.parse(source.pulledAt)
  return Number.isFinite(time) ? time : undefined
}

function stateWords(state: ScriptState, next: number | undefined): string {
  switch (state.kind) {
    case "scheduled":
      return next === undefined ? "Scheduled" : `Next run ${at.format(new Date(next))}`
    case "running":
      return "Running now"
    case "failed":
      return `Last run failed: ${state.message}`
  }
}

export function ScriptLines({
  source,
  script,
  state,
}: {
  source: DashboardSource
  script: SourceScript
  state: ScriptState
}) {
  const last = pulledTime(source)
  const next =
    script.every === undefined || last === undefined
      ? undefined
      : last + periodLength[script.every]
  return (
    <span className="dashboard-script">
      <code className="dashboard-trace-command">{script.command}</code>
      <span className="dashboard-foot-line dashboard-trace-muted">
        {script.every === undefined ? "Ran once" : periodWords[script.every]}
        {last === undefined ? "" : ` · last ran ${at.format(new Date(last))}`}
      </span>
      {script.every === undefined && state.kind === "scheduled" ? null : (
        <span className="dashboard-foot-line" data-script-state={state.kind}>
          <span className="dashboard-foot-dot" aria-hidden="true" />
          {stateWords(state, next)}
        </span>
      )}
    </span>
  )
}

export function scriptStateOf(
  states: ScriptStates | undefined,
  source: string,
): ScriptState {
  return (
    (states && Object.hasOwn(states, source) ? states[source] : undefined) ?? {
      kind: "scheduled",
    }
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
  return (
    <footer className="dashboard-foot" data-dashboard-source="">
      {open ? (
        <div className="dashboard-foot-note" id="dashboard-source-note">
          {sources.map((source) => (
            <dl key={source.id} className="dashboard-foot-source">
              <div>
                <dt>Data</dt>
                <dd>
                  <span>
                    {source.name}
                    <span className="dashboard-trace-muted">
                      {` · ${source.file} · ${source.rows.length} rows`}
                    </span>
                  </span>
                </dd>
              </div>
              <div>
                <dt>Pulled by</dt>
                <dd>
                  {source.script ? (
                    <ScriptLines
                      source={source}
                      script={source.script}
                      state={scriptStateOf(states, source.id)}
                    />
                  ) : (
                    <span className="dashboard-trace-muted">
                      No script. It does not refresh.
                    </span>
                  )}
                </dd>
              </div>
            </dl>
          ))}
          <dl className="dashboard-foot-source">
            <div>
              <dt>Edited by</dt>
              <dd>{editedBy ?? "The chat that made it"}</dd>
            </div>
          </dl>
        </div>
      ) : null}
      <button
        type="button"
        className="artifact-text-button dashboard-foot-toggle"
        aria-expanded={open}
        aria-controls={open ? "dashboard-source-note" : undefined}
        onClick={() => setOpen(!open)}
      >
        Source
        <ChevronDown aria-hidden="true" data-open={open ? "" : undefined} />
      </button>
    </footer>
  )
}
