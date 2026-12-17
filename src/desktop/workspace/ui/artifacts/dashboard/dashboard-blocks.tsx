import { useState } from "react"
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
import { resultOf } from "../../../model/dashboard/trace"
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
        caption={label}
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

function Card({
  title,
  count,
  children,
  wide,
}: {
  title: string
  count?: React.ReactNode
  children: React.ReactNode
  wide?: boolean
}) {
  return (
    <section className="dashboard-card" data-wide={wide ? "" : undefined}>
      <header className="dashboard-card-header">
        <h3>{title}</h3>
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
  const middleResult =
    center === undefined ? undefined : resultOf(evaluations, { metric: center })
  return (
    <Card title={title}>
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
          onSelectedSlicesChange={(ids) => {
            const id = ids[0]
            if (id) open({ metric: id })
          }}
          renderCenter={() =>
            middle && middleResult !== undefined ? (
              <span className="dashboard-donut-center">
                <span className="dashboard-donut-figure">{middleResult}</span>
                <span className="dashboard-donut-caption">{middle.metric.label}</span>
              </span>
            ) : null
          }
        />
        <ul className="dashboard-legend">
          {shares.map((share) => (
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
  "color-mix(in oklab, var(--foreground) 82%, transparent)",
  "color-mix(in oklab, var(--foreground) 22%, transparent)",
  "color-mix(in oklab, var(--foreground) 50%, transparent)",
]

const shortDate = new Intl.DateTimeFormat("en", {
  day: "numeric",
  month: "short",
  timeZone: "UTC",
})

function weekLabel(key: string): string {
  return shortDate.format(new Date(`${key}T00:00:00Z`))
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
    <Card title={label}>
      <Sparkline
        className="dashboard-trend"
        points={parts.map((part, index) => ({ x: index, y: part.value }))}
        variant="line"
        markers="all"
        aria-label={label}
      />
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
  const [all, setAll] = useState(false)
  if (!evaluation || evaluation.value.kind !== "rows") return null
  const { source } = evaluation
  const label = evaluation.metric.label
  const rows = evaluation.value.rows
  const shown = all ? rows : rows.slice(0, firstRows)
  return (
    <Card
      title={label}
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
          onClick={() => setAll(!all)}
        >
          {all ? "Show fewer" : `Show all ${rows.length}`}
        </button>
      ) : null}
    </Card>
  )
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
      return <Trend metric={block.metric} />
    case "bars":
      return <Bars metric={block.metric} />
    case "table":
      return <RowsTable metric={block.metric} />
  }
}
