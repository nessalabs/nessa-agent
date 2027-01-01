import * as React from "react"

import { piecesOf, readWritten, type Stroke } from "../../sketch"
import { ScreenPictureBoundary } from "./screen-picture-boundary"

const late = () =>
  React.lazy<React.ComponentType<{ strokes: readonly Stroke[] }>>(
    () => import("./screen-picture"),
  )

let newest = late()

function Drawing({ strokes }: { strokes: readonly Stroke[] }) {
  const [Picture, setPicture] = React.useState(() => newest)
  return (
    <ScreenPictureBoundary
      onAgain={() => {
        if (newest === Picture) newest = late()
        setPicture(() => newest)
      }}
    >
      <React.Suspense
        fallback={
          <div className="aspect-video w-68 max-w-full rounded-lg bg-foreground/5" />
        }
      >
        <Picture strokes={strokes} />
      </React.Suspense>
    </ScreenPictureBoundary>
  )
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
      {strokes.length ? <Drawing strokes={strokes} /> : null}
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
