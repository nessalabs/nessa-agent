import type { CSSProperties, RefObject } from "react"

import type { PageMark, PutMark } from "../application/card-page"
import { inkOf } from "./ink"

export function Marks({
  marks,
  put,
  labels,
}: {
  marks: readonly PageMark[]
  put: readonly PutMark[]
  labels: RefObject<(HTMLElement | null)[]>
}) {
  return (
    <div className="screen-card-marks" aria-hidden="true">
      <svg width="100%" height="100%">
        {marks.map(({ kind }, at) => {
          const place = put[at]
          if (!place) return null
          const ink = inkOf(kind, place)
          return (
            <g key={at} style={{ "--at": at } as CSSProperties}>
              {ink.map((stroke, part) => (
                <path key={part} d={stroke} pathLength="1" data-edge />
              ))}
              {ink.map((stroke, part) => (
                <path key={part} d={stroke} pathLength="1" />
              ))}
            </g>
          )
        })}
      </svg>
      {marks.map(({ label }, at) =>
        label === null ? null : (
          <span
            key={at}
            ref={(element) => {
              labels.current[at] = element
              return () => void (labels.current[at] = null)
            }}
            className="nessa-text-5"
            data-put={(put[at]?.label && true) || undefined}
            style={
              {
                left: put[at]?.label?.x,
                top: put[at]?.label?.y,
                "--at": at,
              } as CSSProperties
            }
          >
            {label}
          </span>
        ),
      )}
    </div>
  )
}
