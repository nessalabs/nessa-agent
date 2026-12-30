import type { HostDrawing } from "../../host"
import { MiniViewAction } from "@nessa-ui/react/mini-view"

import { headOf } from "./ink"

const HEAD = 44

export function CardDrawing({
  drawing: { parts, steps },
  step,
  text,
  onStep,
}: {
  drawing: HostDrawing
  step: number
  text: string
  onStep: (to: "next" | "back") => void
}) {
  const now = steps[step]
  const isLast = step === steps.length - 1
  return (
    <div className="screen-card-drawing">
      <svg viewBox="0 0 1600 900" aria-hidden="true">
        {parts.map((part) => {
          const { name, points } = part
          const { x = 0, y = 0 } =
            now?.moved?.find(({ names }) => names.includes(name)) ?? {}
          const given = Math.abs((points[0]?.y ?? 0) - (points[1]?.y ?? 0))
          const height = now?.heights?.find((each) => each.name === name)?.height
          return (
            <g
              key={name}
              data-color={part.color}
              data-filled={part.filled || part.kind === "word" || undefined}
              data-hidden={now?.hidden?.includes(name) || undefined}
              style={{ transform: `translate(${x}px, ${y}px)` }}
            >
              <Part
                part={part}
                tall={height === undefined || given === 0 ? 1 : height / given}
              />
            </g>
          )
        })}
      </svg>
      <div className="screen-card-lines">
        {steps.map(({ text: line }, at) =>
          at === step ? null : (
            <p key={at} aria-hidden="true">
              {line}
            </p>
          ),
        )}
        <p role="status">{text}</p>
      </div>
      {steps.length < 2 ? null : (
        <div className="screen-card-steps">
          <span role="img" aria-label={`Step ${step + 1} of ${steps.length}`}>
            {steps.map((_, at) => (
              <i key={at} data-on={at <= step || undefined} />
            ))}
          </span>
          <MiniViewAction
            size="small"
            emphasis="quiet"
            disabled={step === 0}
            onClick={() => onStep("back")}
          >
            Back
          </MiniViewAction>
          <MiniViewAction size="small" emphasis="main" onClick={() => onStep("next")}>
            {isLast ? "See it again" : "Next"}
          </MiniViewAction>
        </div>
      )}
    </div>
  )
}

function Part({
  part: { kind, points, word },
  tall,
}: {
  part: HostDrawing["parts"][number]
  tall: number
}) {
  const [from = { x: 0, y: 0 }, to = from] = points
  const [x, y] = [Math.min(from.x, to.x), Math.min(from.y, to.y)]
  const [width, height] = [Math.abs(from.x - to.x), Math.abs(from.y - to.y)]
  const path = points.map((point) => `${point.x} ${point.y}`).join(" L ")
  switch (kind) {
    case "box":
      return (
        <rect {...{ x, y, width, height }} style={{ transform: `scaleY(${tall})` }} />
      )
    case "circle":
      return (
        <ellipse cx={x + width / 2} cy={y + height / 2} rx={width / 2} ry={height / 2} />
      )
    case "line":
      return <path d={`M ${path}`} data-open />
    case "arrow":
      return <path d={`M ${path} ${headOf(from, to, HEAD)}`} data-open />
    case "shape":
      return <path d={`M ${path} Z`} />
    case "word":
      return (
        <text x={from.x} y={from.y}>
          {word}
        </text>
      )
  }
}
