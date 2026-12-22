import type { HeldChange } from "../../../cloud/model/held"
import type { PressedNote } from "./use-building"

export function isBusy({ kind }: HeldChange<unknown>): boolean {
  return kind === "sending" || kind === "confirming"
}

interface NoteProps {
  note: PressedNote | undefined
  isRetriedBelow?: boolean
}

export function PressNote({ note, isRetriedBelow = false }: NoteProps) {
  return (
    <div className="publish-problem building-note" role="status" {...refused(note)}>
      {note ? <span>{note.words}</span> : null}
      <NoteActions note={note} isRetriedBelow={isRetriedBelow} className="publish-text" />
    </div>
  )
}

export function NoteWords({ note, isRetriedBelow = false }: NoteProps) {
  return (
    <>
      {note?.words}{" "}
      <NoteActions
        note={note}
        isRetriedBelow={isRetriedBelow}
        className="building-again"
      />
    </>
  )
}

export function refused(note: PressedNote | undefined): { "data-refused"?: "" } {
  return note?.isRefused ? { "data-refused": "" } : {}
}

function NoteActions({
  note,
  isRetriedBelow,
  className,
}: NoteProps & { className: string }) {
  if (!note) return null
  const { about, again, aside } = note
  return (
    <>
      {again && !(isRetriedBelow && about === "press") ? (
        <button type="button" className={className} onClick={again}>
          Try again
        </button>
      ) : null}
      {aside ? (
        <button type="button" className={className} onClick={aside}>
          See what’s there now
        </button>
      ) : null}
    </>
  )
}
