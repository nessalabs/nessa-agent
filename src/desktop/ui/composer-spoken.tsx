import type { ComposerNote } from "./composer"

export function ComposerSpoken({
  notes,
}: {
  notes: readonly (ComposerNote | undefined)[]
}) {
  const said = notes.flatMap((note) => (note?.tone === "warning" ? [note.text] : []))
  return (
    <span className="desktop-composer-spoken" role="status" aria-live="polite">
      {said.join(" ")}
    </span>
  )
}
