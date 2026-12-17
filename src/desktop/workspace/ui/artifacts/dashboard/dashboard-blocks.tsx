import { useRef, useState } from "react"
import { ChevronRight } from "lucide-react"
import { ChartTooltip } from "@nessa-ui/react/chart-tooltip"
import { Meter } from "@nessa-ui/react/meter"
import { PieChart } from "@nessa-ui/react/pie-chart"
import { Sparkline } from "@nessa-ui/react/sparkline"
import { Stat } from "@nessa-ui/react/stat"
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@nessa-ui/react/table"
import type { Block, StatItem } from "../../../model/dashboard/dashboard"
import {
  formatValue,
  headlineOf,
  type Evaluation,
  type Part,
} from "../../../model/dashboard/evaluate"
import type { TraceTarget } from "../../../model/dashboard/trace"
import { Traced, useTraceReach } from "./traced"
import { rowLine } from "./row-line"

function useEvaluation(metric: string): Evaluation | undefined {
  return useTraceReach().evaluations.get(metric)
}

function numberOf(evaluation: Evaluation | undefined): number | undefined {
  return evaluation ? headlineOf(evaluation.value) : undefined
}

function partsOf(evaluation: Evaluation | undefined): readonly Part[] {
  const value = evaluation?.value
  return value && (value.kind === "groups" || value.kind === "series") ? value.parts : []
}

function StatTile({ item }: { item: StatItem }) {
  const evaluation = useEvaluation(item.metric)
  const whole = useEvaluation(item.of ?? "")
  const trend = useEvaluation(item.trend ?? "")
  if (!evaluation) return null
  const label = evaluation.metric.label
  const fraction =
    evaluation.metric.format === "percent" ? numberOf(evaluation) : undefined
  const points = partsOf(trend).map((part, index) => ({ x: index, y: part.value }))
  return (
    <div className="dashboard-tile" data-dashboard-tile={item.metric}>
      <Stat
        caption={<DrillTitle title={label} drill={{ metric: item.metric }} />}
        value={<Traced target={{ metric: item.metric }} label={label} />}
        of={
          whole ? (
            <>
              <span className="dashboard-of">/</span>
              <Traced target={{ metric: whole.metric.id }} label={whole.metric.label} />
            </>
          ) : undefined
        }
      >
        {item.meter && fraction !== undefined ? (
          <Meter className="dashboard-tile-meter" value={fraction} label={label} />
        ) : null}
        {trend && points.length > 1 ? (
          <Sparkline
            className="dashboard-tile-trend"
            points={points}
            variant="line"
            aria-label={trend.metric.label}
          />
        ) : null}
      </Stat>
    </div>
  )
}

function DrillTitle({ title, drill }: { title: string; drill?: TraceTarget }) {
  const { drill: show } = useTraceReach()
  if (!drill) return <>{title}</>
  return (
    <button
      type="button"
      className="dashboard-drill"
      aria-label={`${title}. Show the rows behind it`}
      data-drill={drill.metric}
      onClick={() => show(drill)}
    >
      {title}
      <ChevronRight aria-hidden="true" />
    </button>
  )
}

function Card({
  title,
  drill,
  count,
  children,
  wide,
}: {
  title: string
  drill?: TraceTarget
  count?: React.ReactNode
  children: React.ReactNode
  wide?: boolean
}) {
  return (
    <section className="dashboard-card" data-wide={wide ? "" : undefined}>
      <header className="dashboard-card-header">
        <h3>
          <DrillTitle title={title} drill={drill} />
        </h3>
        {count}
      </header>
      {children}
    </section>
  )
}

function Donut({
  title,
  metrics,
  center,
}: {
  title: string
  metrics: readonly string[]
  center: string | undefined
}) {
  const { evaluations, shown, open } = useTraceReach()
  const shares = metrics.flatMap((id, index) => {
    const evaluation = evaluations.get(id)
    const value = numberOf(evaluation)
    return evaluation && value !== undefined
      ? [
          {
            id,
            label: evaluation.metric.label,
            value,
            color: donutInks[index % donutInks.length],
          },
        ]
      : []
  })
  const middle = center === undefined ? undefined : evaluations.get(center)
  const legend = metrics.flatMap((id, index) => {
    const evaluation = evaluations.get(id)
    return evaluation
      ? [
          {
            id,
            label: evaluation.metric.label,
            color: donutInks[index % donutInks.length],
          },
        ]
      : []
  })
  return (
    <Card title={title} drill={center === undefined ? undefined : { metric: center }}>
      <div className="dashboard-donut">
        <PieChart
          className="dashboard-donut-chart"
          slices={shares}
          innerRadius={0.74}
          padAngle={1.2}
          cornerRadius={3}
          labels="none"
          aria-label={title}
          selectedSliceIds={shown && metrics.includes(shown.metric) ? [shown.metric] : []}
          renderHoverDetail={({ context }) => (
            <span className="dashboard-tip">
              <span className="dashboard-tip-label">{context.slice.label}</span>
              <span className="dashboard-tip-value">
                {`${formatValue(context.value, "number")} · ${formatValue(context.share, "percent")}`}
              </span>
            </span>
          )}
          onSelectedSlicesChange={(ids) => {
            const id = ids[0]
            if (id) open({ metric: id })
          }}
          renderCenter={() =>
            middle ? (
              <span className="dashboard-donut-center">
                <Traced
                  target={{ metric: middle.metric.id }}
                  label={middle.metric.label}
                  className="dashboard-number dashboard-donut-figure"
                />
                <span className="dashboard-donut-caption">{middle.metric.label}</span>
              </span>
            ) : null
          }
        />
        <ul className="dashboard-legend">
          {legend.map((share) => (
            <li key={share.id}>
              <span className="dashboard-swatch" style={{ background: share.color }} />
              <span className="dashboard-legend-label">{share.label}</span>
              <Traced target={{ metric: share.id }} label={share.label} />
            </li>
          ))}
        </ul>
      </div>
    </Card>
  )
}

const donutInks = [
  "var(--dashboard-series-1)",
  "var(--dashboard-series-2)",
  "var(--dashboard-series-3)",
]

const shortDate = new Intl.DateTimeFormat("en", {
  day: "numeric",
  month: "short",
  timeZone: "UTC",
})

function weekLabel(key: string): string {
  return shortDate.format(new Date(`${key}T00:00:00Z`))
}

function TrendChart({
  metric,
  label,
  parts,
}: {
  metric: string
  label: string
  parts: readonly Part[]
}) {
  const { open } = useTraceReach()
  const [hovered, setHovered] = useState<number | undefined>(undefined)
  const box = useRef<HTMLDivElement>(null)
  return (
    <div
      className="dashboard-trend"
      ref={box}
      onPointerLeave={() => setHovered(undefined)}
    >
      <Sparkline
        className="dashboard-trend-line"
        points={parts.map((part, index) => ({ x: index, y: part.value }))}
        variant="line"
        markers="all"
        aria-label={label}
        renderPoint={(place) => {
          const part = parts[place.point.x]
          if (!part) return null
          return (
            <>
              <button
                type="button"
                className="dashboard-trend-hit"
                style={{ left: place.left, width: place.right - place.left }}
                aria-label={`${label}, week of ${weekLabel(part.key)}, ${formatValue(part.value, "number")}. Show where it comes from`}
                data-traced={`${metric}:${part.key}`}
                onPointerEnter={() => setHovered(place.index)}
                onFocus={() => setHovered(place.index)}
                onBlur={() => setHovered(undefined)}
                onClick={() => open({ metric, part: part.key })}
              />
              {hovered === place.index ? (
                <ChartTooltip
                  anchor={{ x: place.x, y: place.y }}
                  boundary={box}
                  className="dashboard-tip"
                >
                  <span className="dashboard-tip-label">
                    Week of {weekLabel(part.key)}
                  </span>
                  <span className="dashboard-tip-value">
                    {formatValue(part.value, "number")}
                  </span>
                </ChartTooltip>
              ) : null}
            </>
          )
        }}
      />
    </div>
  )
}

function Trend({ metric }: { metric: string }) {
  const evaluation = useEvaluation(metric)
  const parts = partsOf(evaluation)
  if (!evaluation || parts.length === 0) return null
  const value = evaluation.value
  if (
    value.kind !== "series" ||
    value.busiest === undefined ||
    value.latest === undefined
  )
    return null
  const label = evaluation.metric.label
  const busiest = value.busiest
  const latest = value.latest
  const first = parts[0]?.key ?? latest
  return (
    <Card title={label} drill={{ metric }}>
      <TrendChart metric={metric} label={label} parts={parts} />
      <div className="dashboard-trend-axis" aria-hidden="true">
        <span>{weekLabel(first)}</span>
        <span>{weekLabel(latest)}</span>
      </div>
      <dl className="dashboard-facts">
        <div>
          <dt>Busiest week</dt>
          <dd>
            <Traced target={{ metric, part: busiest }} label={`${label}, busiest week`} />
            <span className="dashboard-fact-note">{weekLabel(busiest)}</span>
          </dd>
        </div>
        <div>
          <dt>Latest week</dt>
          <dd>
            <Traced target={{ metric, part: latest }} label={`${label}, latest week`} />
            <span className="dashboard-fact-note">{weekLabel(latest)}</span>
          </dd>
        </div>
      </dl>
    </Card>
  )
}

function Bars({ metric }: { metric: string }) {
  const evaluation = useEvaluation(metric)
  const parts = partsOf(evaluation)
  if (!evaluation) return null
  const label = evaluation.metric.label
  const most = Math.max(1, ...parts.map((part) => part.value))
  return (
    <Card
      title={label}
      drill={{ metric }}
      wide
      count={
        <Traced
          target={{ metric }}
          label={label}
          className="dashboard-number dashboard-card-count"
        />
      }
    >
      <div className="dashboard-bars">
        {parts.map((part) => (
          <Traced
            key={part.key}
            target={{ metric, part: part.key }}
            label={`${label}: ${part.key}`}
            className="dashboard-bar"
          >
            <span className="dashboard-bar-label">{part.key}</span>
            <Meter
              value={part.value / most}
              label={part.key}
              valueText={formatValue(part.value, "number")}
            />
            <span className="dashboard-bar-value">
              {formatValue(part.value, "number")}
            </span>
          </Traced>
        ))}
      </div>
    </Card>
  )
}

const firstRows = 6

function RowsTable({ metric }: { metric: string }) {
  const evaluation = useEvaluation(metric)
  const { drill } = useTraceReach()
  if (!evaluation || evaluation.value.kind !== "rows") return null
  const { source } = evaluation
  const label = evaluation.metric.label
  const rows = evaluation.value.rows
  const shown = rows.slice(0, firstRows)
  return (
    <Card
      title={label}
      drill={{ metric }}
      wide
      count={
        <Traced
          target={{ metric }}
          label={label}
          className="dashboard-number dashboard-card-count"
        />
      }
    >
      <Table className="dashboard-table">
        <TableHeader>
          <TableRow>
            <TableHead className="dashboard-table-id">#</TableHead>
            <TableHead>Title</TableHead>
            <TableHead className="dashboard-table-meta">Labels</TableHead>
          </TableRow>
        </TableHeader>
        <TableBody>
          {shown.map((index) => {
            const line = rowLine(source.rows[index], index)
            return (
              <TableRow key={index}>
                <TableCell className="dashboard-table-id">{line.id}</TableCell>
                <TableCell className="dashboard-table-title">{line.text}</TableCell>
                <TableCell className="dashboard-table-meta">
                  {line.tags.join(", ") || "–"}
                </TableCell>
              </TableRow>
            )
          })}
        </TableBody>
      </Table>
      {rows.length > firstRows ? (
        <button
          type="button"
          className="artifact-text-button dashboard-more"
          onClick={() => drill({ metric })}
        >
          {`Show all ${rows.length}`}
        </button>
      ) : null}
    </Card>
  )
}

function ProblemCard({ metric }: { metric: string }) {
  const evaluation = useEvaluation(metric)
  if (evaluation?.value.kind !== "problem") return null
  const label = evaluation.metric.label
  return (
    <Card
      title={label}
      drill={{ metric }}
      count={
        <Traced
          target={{ metric }}
          label={label}
          className="dashboard-number dashboard-card-count"
        />
      }
    >
      <p className="dashboard-card-problem">{evaluation.value.problem}</p>
    </Card>
  )
}

function OneMetric({ metric, children }: { metric: string; children: React.ReactNode }) {
  const evaluation = useEvaluation(metric)
  return evaluation?.value.kind === "problem" ? <ProblemCard metric={metric} /> : children
}

export function DashboardBlock({ block }: { block: Block }) {
  switch (block.kind) {
    case "stats":
      return (
        <div className="dashboard-stats">
          {block.items.map((item, index) => (
            <StatTile key={`${index}:${item.metric}`} item={item} />
          ))}
        </div>
      )
    case "split":
      return (
        <div className="dashboard-split">
          {block.items.map((item, index) => (
            <DashboardBlock key={index} block={item} />
          ))}
        </div>
      )
    case "donut":
      return <Donut title={block.title} metrics={block.metrics} center={block.center} />
    case "trend":
      return (
        <OneMetric metric={block.metric}>
          <Trend metric={block.metric} />
        </OneMetric>
      )
    case "bars":
      return (
        <OneMetric metric={block.metric}>
          <Bars metric={block.metric} />
        </OneMetric>
      )
    case "table":
      return (
        <OneMetric metric={block.metric}>
          <RowsTable metric={block.metric} />
        </OneMetric>
      )
  }
}
