import * as React from "react"

import { boxOf, inkOf, piecesOf, readWritten, type Spot, type Stroke } from "../../sketch"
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

const WrittenScreen = React.memo(function WrittenScreen({
  lines,
  isOver,
}: {
  lines: string
  isOver: boolean
}) {
  const { say, strokes, choices, sign } = React.useMemo(
    () => readWritten(lines, isOver),
    [lines, isOver],
  )
  if (!say && !strokes.length && !choices.length && !sign) return null
  return (
    <figure data-written-screen="" className="my-2 flex max-w-68 flex-col gap-2">
      {strokes.length ? (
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
      ) : null}
      {say || sign || choices.length ? (
        <figcaption className="flex flex-col gap-1">
          {say ? <p>{say}</p> : null}
          {sign ? (
            <>
              <p className="font-medium">{sign.title}</p>
              <ul className="grid grid-cols-[auto_1fr_auto] gap-x-2 gap-y-1">
                {sign.rows.map(({ line, color, text, time }, at) => (
                  <li key={at} className="col-span-3 grid grid-cols-subgrid items-center">
                    <span className="flex items-center gap-1.5 font-medium">
                      <span
                        aria-hidden="true"
                        className="size-2 rounded-full"
                        style={{ backgroundColor: color }}
                      />
                      {line}
                    </span>
                    <span className="min-w-0">{text}</span>
                    <span className="text-muted-foreground tabular-nums">{time}</span>
                  </li>
                ))}
              </ul>
              {sign.source ? (
                <p className="text-muted-foreground">Found by Nessa on {sign.source}</p>
              ) : null}
            </>
          ) : null}
          {choices.length ? (
            <ul className="text-muted-foreground">
              {choices.map(({ label }) => (
                <li key={label}>{label}</li>
              ))}
            </ul>
          ) : null}
        </figcaption>
      ) : null}
    </figure>
  )
})

export function WithScreens({
  text,
  isWriting,
  words,
}: {
  text: string
  isWriting: boolean
  words: (text: string, isWriting: boolean, at: number) => React.ReactNode
}) {
  const pieces = piecesOf(text, isWriting)
  return pieces.map((piece, at) => (
    <React.Fragment key={at}>
      {piece.kind === "words" ? (
        words(piece.text, isWriting && at === pieces.length - 1, at)
      ) : (
        <WrittenScreen lines={piece.lines} isOver={piece.isOver} />
      )}
    </React.Fragment>
  ))
}
