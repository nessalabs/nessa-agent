import type { HeldChange } from "../../../cloud/model/held"
import type { PressedNote } from "./use-building"

export function isBusy({ kind }: HeldChange<unknown>): boolean {
  return kind === "sending" || kind === "confirming"
}

export function PressNote({
  note,
  isRetriedBelow = false,
}: {
  note: PressedNote | undefined
  isRetriedBelow?: boolean
}) {
  return (
    <p className="building-note" role="status">
      <NoteWords note={note} isRetriedBelow={isRetriedBelow} />
    </p>
  )
}

export function NoteWords({
  note,
  isRetriedBelow,
}: {
  note: PressedNote | undefined
  isRetriedBelow: boolean
}) {
  if (!note) return null
  const { about, words, again, aside } = note
  return (
    <>
      {words}
      {again && !(isRetriedBelow && about === "press") ? (
        <>
          {" "}
          <button
            type="button"
            className="building-text"
            data-strong=""
            data-inline=""
            onClick={again}
          >
            Try again
          </button>
        </>
      ) : null}
      {aside ? (
        <>
          {" "}
          <button
            type="button"
            className="building-text"
            data-strong=""
            data-inline=""
            onClick={aside}
          >
            See what’s there now
          </button>
        </>
      ) : null}
    </>
  )
}
