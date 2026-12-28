import { Button } from "@nessa-ui/react/button"
import { clashStep, draftStep, isSamePress, mayBuild } from "../../model/building"
import type { PageDraft } from "../../model/page"
import { isBusy, NoteWords, refused } from "./press-note"
import type { Sharing } from "../use-sharing"
import { useBuilding } from "./use-building"
import "./builders.css"

export function draftName({ version, by }: PageDraft): string {
  return version === undefined ? `${by}’s draft` : `Draft ${version}`
}

export function DraftBar({
  sharing,
  onMerge,
}: {
  sharing: Sharing
  onMerge: () => void
}) {
  const { read, change, isWaiting, press, note } = useBuilding(sharing)
  if (read.kind !== "read" || !mayBuild(read.value.page)) return null
  const step = draftStep(read.value.page)
  if (step.kind === "none") return null
  const isAgain =
    change.kind === "unsure" &&
    step.kind === "open" &&
    isSamePress(change.change, step.publish)
  const mayMerge = clashStep(read.value).kind !== "settled"
  return (
    <div className="building-strip" role="group" aria-label="Draft">
      <span>
        {draftName(step.draft)}{" "}
        <small role="status" {...refused(note)}>
          {note ? (
            <NoteWords note={note} isRetriedBelow={isAgain} />
          ) : step.kind === "old" ? (
            "is older than what people see"
          ) : (
            "on test content"
          )}
        </small>
      </span>
      {step.kind === "open" ? (
        <Button
          variant="inverse"
          size="28"
          disabled={isWaiting}
          onClick={() => press(step.publish)}
        >
          {isAgain
            ? "Try again"
            : isBusy(change) &&
                change.kind !== "none" &&
                isSamePress(change.change, step.publish)
              ? "Publishing…"
              : "Publish draft"}
        </Button>
      ) : mayMerge ? (
        <Button variant="tinted" size="28" disabled={isWaiting} onClick={onMerge}>
          Merge…
        </Button>
      ) : null}
    </div>
  )
}
