import { ArrowLeft, Maximize2, Minimize2, X } from "lucide-react"
import { CodeBlock } from "@nessa-ui/react/code-block"
import { inputName, type Trace, type TraceTarget } from "../../../model/dashboard/trace"
import { rowLine } from "./row-line"
import { RowsGrid } from "./rows-grid"
import { ScriptLines, type ScriptState } from "./dashboard-source"

const firstRows = 8

const pulledAt = new Intl.DateTimeFormat("en", {
  day: "numeric",
  month: "short",
  hour: "numeric",
  minute: "2-digit",
  timeZone: "UTC",
  timeZoneName: "short",
})

function pulledOn(at: string | undefined): string | undefined {
  if (at === undefined) return undefined
  const time = Date.parse(at)
  return Number.isFinite(time) ? pulledAt.format(new Date(time)) : undefined
}

export function TracePanel({
  trace,
  canGoBack,
  full,
  scriptState,
  onSize,
  onBack,
  onClose,
  onFollow,
}: {
  trace: Trace
  canGoBack: boolean
  full: boolean
  scriptState: ScriptState
  onSize: () => void
  onBack: () => void
  onClose: () => void
  onFollow: (target: TraceTarget) => void
}) {
  const { source } = trace
  const rows = trace.rows.slice(0, firstRows)
  const when = pulledOn(source.pulledAt)
  return (
    <aside
      className="artifact-rail dashboard-trace"
      aria-label={`Where ${trace.label} comes from`}
      data-dashboard-trace=""
    >
      <header className="artifact-rail-header dashboard-trace-header">
        {canGoBack ? (
          <button
            type="button"
            className="artifact-icon-button"
            aria-label="Back"
            onClick={onBack}
          >
            <ArrowLeft />
          </button>
        ) : null}
        <span className="dashboard-trace-heading">Where this comes from</span>
        <button
          type="button"
          className="artifact-icon-button"
          aria-label={full ? "Show beside the dashboard" : "Show full size"}
          aria-pressed={full}
          onClick={onSize}
        >
          {full ? <Minimize2 /> : <Maximize2 />}
        </button>
        <button
          type="button"
          className="artifact-icon-button"
          aria-label="Close"
          onClick={onClose}
        >
          <X />
        </button>
      </header>
      <div className="dashboard-trace-body">
        <section className="dashboard-trace-lead">
          <h3 className="dashboard-trace-title">{trace.label}</h3>
          <p className="dashboard-trace-about">{trace.description}</p>
          <p className="dashboard-trace-result" data-trace-result="">
            {trace.result}
          </p>
          {trace.problem ? (
            <p className="dashboard-trace-problem">{trace.problem}</p>
          ) : null}
          {trace.parts ? (
            <ul className="dashboard-trace-parts" aria-label="Result">
              {trace.parts.map((part) => (
                <li key={part.key}>
                  <span className="dashboard-trace-row-text">{part.key}</span>
                  <span>{part.result}</span>
                </li>
              ))}
            </ul>
          ) : null}
        </section>
        <section className="dashboard-trace-section">
          <h4>Formula</h4>
          <CodeBlock
            className="dashboard-trace-code"
            language="ts"
            code={trace.code}
            wrap
          />
          {trace.inputs.length > 0 ? (
            <ul className="dashboard-trace-inputs">
              {trace.inputs.map((input) => (
                <li key={`${input.target.metric}:${input.target.part ?? ""}`}>
                  <button
                    type="button"
                    className="dashboard-trace-row"
                    onClick={() => onFollow(input.target)}
                  >
                    <code className="dashboard-trace-name">
                      {inputName(input.target.metric)}
                    </code>
                    <span className="dashboard-trace-row-text">{input.label}</span>
                    <span className="dashboard-trace-row-value">{input.result}</span>
                  </button>
                </li>
              ))}
            </ul>
          ) : null}
        </section>
        <section className="dashboard-trace-section">
          <h4>Source</h4>
          <dl className="dashboard-trace-source">
            <div>
              <dt>Data</dt>
              <dd>{source.name}</dd>
            </div>
            <div>
              <dt>File</dt>
              <dd>
                <code>{source.file}</code>
                <span className="dashboard-trace-muted">{` · ${source.rows.length} rows`}</span>
              </dd>
            </div>
            {source.script ? (
              <div>
                <dt>Pulled by</dt>
                <dd className="dashboard-trace-script">
                  <ScriptLines
                    source={source}
                    script={source.script}
                    state={scriptState}
                  />
                </dd>
              </div>
            ) : null}
            {when && !source.script ? (
              <div>
                <dt>Pulled</dt>
                <dd>{when}</dd>
              </div>
            ) : null}
          </dl>
          {source.note ? <p className="dashboard-trace-muted">{source.note}</p> : null}
        </section>
        <section className="dashboard-trace-section">
          <h4>
            Rows used <span className="dashboard-trace-muted">{trace.rows.length}</span>
          </h4>
          {trace.rows.length === 0 ? (
            <p className="dashboard-trace-muted">No rows.</p>
          ) : full ? (
            <RowsGrid
              source={source}
              rows={trace.rows}
              label={`Rows behind ${trace.label}`}
            />
          ) : (
            <ol className="dashboard-trace-rows">
              {rows.map((index) => {
                const line = rowLine(source.rows[index], index)
                return (
                  <li key={index} className="dashboard-trace-source-row">
                    <span className="dashboard-trace-row-id">{line.id}</span>
                    <span className="dashboard-trace-row-text">{line.text}</span>
                    {line.state ? (
                      <span className="dashboard-trace-row-meta">{line.state}</span>
                    ) : null}
                  </li>
                )
              })}
            </ol>
          )}
          {!full && trace.rows.length > firstRows ? (
            <button
              type="button"
              className="artifact-text-button dashboard-more"
              onClick={onSize}
            >
              {`Show all ${trace.rows.length}`}
            </button>
          ) : null}
        </section>
      </div>
    </aside>
  )
}
