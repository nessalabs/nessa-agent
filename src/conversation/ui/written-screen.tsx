import * as React from "react"

import { isDrawn, isShown, piecesOf, saidIn } from "../../sketch"
import { ScreenPictureBoundary } from "./screen-picture-boundary"

interface Block {
  readonly lines: string
  readonly isOver: boolean
}

const late = () =>
  React.lazy<React.ComponentType<Block>>(() => import("./screen-picture"))

let newest = late()

function WrittenScreen(block: Block) {
  const [Picture, setPicture] = React.useState(() => newest)
  if (!isShown(block.lines)) return null
  const said = saidIn(block.lines)
  const words = said ? <p>{said}</p> : null
  return (
    <ScreenPictureBoundary
      words={words}
      onAgain={() => {
        if (newest === Picture) newest = late()
        setPicture(() => newest)
      }}
    >
      <React.Suspense
        fallback={
          <div className="my-2 flex max-w-68 flex-col gap-2 empty:hidden">
            {isDrawn(block.lines) ? (
              <div className="aspect-video w-68 max-w-full rounded-lg bg-foreground/5" />
            ) : null}
            {words}
          </div>
        }
      >
        <Picture {...block} />
      </React.Suspense>
    </ScreenPictureBoundary>
  )
}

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
