import * as React from "react"

import { boxOf, inkOf, type Spot, type Stroke } from "../../sketch"
import "../../sketch/ui/colors.css"

const ACROSS = 1.6
const DOWN = 0.9
const ROOM = 50
const LEAST_WIDE = 420
const PICTURE = { width: 544, height: 306 }
const LABEL = { gap: 14, letter: 13.2, edge: 12, under: 22 }

interface Drawn extends Stroke {
  readonly path: readonly Spot[]
}

function inPicture(strokes: readonly Stroke[]): readonly Drawn[] {
  const spots = strokes.flatMap(({ from, to }) => [from, to])
  const { x, y, right, bottom } = boxOf(
    spots.map((spot) => ({ x: spot.x * ACROSS, y: spot.y * DOWN })),
  )
  const scale = Math.min(
    PICTURE.width / Math.max(LEAST_WIDE, right - x + 2 * ROOM),
    PICTURE.height / (bottom - y + 2 * ROOM),
  )
  const put = (spot: Spot): Spot => ({
    x: PICTURE.width / 2 + (spot.x * ACROSS - (x + right) / 2) * scale,
    y: PICTURE.height / 2 + (spot.y * DOWN - (y + bottom) / 2) * scale,
  })
  return strokes.map((stroke) => ({
    ...stroke,
    from: put(stroke.from),
    to: put(stroke.to),
    path: stroke.path?.map(put) ?? [],
  }))
}

function labelAt({ kind, from, to, label = "" }: Drawn): Spot {
  const { width, height } = PICTURE
  const { x, y, right, bottom } = boxOf([from, to])
  const takes = [...label].length * LABEL.letter
  const isUnder = kind === "underline"
  const after = right + LABEL.gap
  const before = x - LABEL.gap - takes
  const fits = after + takes <= width - LABEL.edge
  const across = isUnder ? x : fits ? after : before
  const down = isUnder ? bottom + LABEL.under : (y + bottom) / 2
  const within = (at: number, most: number) =>
    Math.max(LABEL.edge, Math.min(at, most - LABEL.edge))
  return { x: within(across, width - takes), y: within(down, height - LABEL.edge) }
}

const ScreenPicture = React.memo(function ScreenPicture({
  strokes,
}: {
  strokes: readonly Stroke[]
}) {
  return (
    <svg
      role="img"
      aria-label="What Nessa drew on the screen"
      viewBox={`0 0 ${PICTURE.width} ${PICTURE.height}`}
      className="sketch-colors sketch-paper w-full rounded-lg"
    >
      {inPicture(strokes).map((stroke, at) => (
        <g key={at} data-color={stroke.color ?? "mark"}>
          {inkOf(stroke, stroke).map((ink, part) => (
            <path key={part} d={ink} />
          ))}
          {stroke.label ? <text {...labelAt(stroke)}>{stroke.label}</text> : null}
        </g>
      ))}
    </svg>
  )
})

export default ScreenPicture
