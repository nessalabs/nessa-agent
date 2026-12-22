import { useState } from "react"
import { BarChart } from "@nessa-ui/react/bar-chart"
import { useHeld } from "../../cloud"
import type { PublishSource } from "../application/ports"
import { visitTotal, type VisitDay, type VisitSpan } from "../model/visits"
import { Pick } from "./pick"
import { ReadShown } from "./read-shown"
import "./publish.css"

const spans = { week: "Last 7 days", month: "Last 30 days" } as const
const daysIn: Readonly<Record<keyof typeof spans, VisitSpan>> = { week: 7, month: 30 }
const dayName = new Intl.DateTimeFormat(undefined, {
  day: "numeric",
  month: "short",
  timeZone: "UTC",
})

const opensOf = (count: number) => (count === 1 ? "1 open" : `${count} opens`)

export function PageVisits({
  source,
  pageId,
}: {
  source: PublishSource
  pageId: string
}) {
  const [span, setSpan] = useState<keyof typeof spans>("month")
  const { read } = useHeld<readonly VisitDay[]>(`visits:${pageId}:${span}`, {
    read: () => source.visits(pageId, daysIn[span]),
    follow: (changed) => source.follow(changed),
  })
  const days = read.kind === "read" ? read.value : undefined
  const total = days ? visitTotal(days) : undefined
  return (
    <>
      <div className="publish-stats">
        <span>
          <strong>{total ?? "–"}</strong> {total === 1 ? "open" : "opens"}
        </span>
        <Pick value={span} names={spans} label="Shown days" onPick={setSpan} />
      </div>
      <ReadShown read={read}>
        {(shown) => (
          <BarChart
            className="publish-visits"
            aria-label="Opens per day"
            bars={[...shown].reverse().map(({ day, opens }) => ({
              id: day,
              label: dayName.format(Date.parse(day)),
              value: opens,
            }))}
            formatValue={opensOf}
            endLabel="Today"
          />
        )}
      </ReadShown>
    </>
  )
}
