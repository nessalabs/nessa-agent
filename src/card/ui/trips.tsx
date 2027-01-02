import type { CSSProperties } from "react"

import type { HostTrips } from "../../host"
import { signOf } from "./sign"

const SHORT = 5

export function CardTrips({ trips: { title, rows, source } }: { trips: HostTrips }) {
  const isLong = rows.some(({ time = "", note = "" }) =>
    [time, note].some((each) => [...each].length > SHORT),
  )
  return (
    <>
      <section className="screen-card-sign" aria-label={title}>
        <h2>{title}</h2>
        <ul data-stacked={isLong || undefined}>
          {rows.map((row, at) => {
            const { ink, hasRing } = signOf(row.color, row.letters)
            const color = { "--line": row.color } as CSSProperties
            return (
              <li key={at}>
                <b
                  data-ink={ink}
                  data-ring={hasRing || undefined}
                  data-letters={Math.min([...row.line].length, 3)}
                  style={color}
                >
                  <span>{row.line}</span>
                </b>
                <span>{row.text}</span>
                <div>
                  <span>{row.time}</span>
                  <span>{row.note}</span>
                </div>
              </li>
            )
          })}
        </ul>
      </section>
      {source ? (
        <p className="screen-card-quiet nessa-text-4">Found by Nessa on {source}</p>
      ) : null}
    </>
  )
}
