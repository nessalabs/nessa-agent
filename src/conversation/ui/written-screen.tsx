import * as React from "react"

import { piecesOf } from "../../sketch"

const NotLoaded = () => (
  <p className="text-muted-foreground">This drawing did not load.</p>
)

const ScreenPicture = React.lazy<React.ComponentType<{ lines: string; isOver: boolean }>>(
  () => import("./screen-picture").catch(() => ({ default: NotLoaded })),
)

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
        <React.Suspense fallback={null}>
          <ScreenPicture lines={piece.lines} isOver={piece.isOver} />
        </React.Suspense>
      )}
    </React.Fragment>
  ))
}
