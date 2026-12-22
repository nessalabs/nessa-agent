import { Button } from "@nessa-ui/react/button"
import { clashStep, draftStep, mayBuild } from "../../model/building"
import type { PageDraft, PublishedPage } from "../../model/page"
import { isBusy, NoteWords } from "./press-note"
import { useBuilding } from "./use-building"
import "./builders.css"

export function draftName({ version, by }: PageDraft): string {
  return version === undefined ? `${by}’s draft` : `Draft ${version}`
}

export function DraftBar({
  page: { pageId },
  onMerge,
}: {
  page: Pick<PublishedPage, "pageId">
  onMerge: () => void
}) {
  const { read, change, press, note } = useBuilding(pageId)
  if (read.kind !== "read" || !mayBuild(read.value.page)) return null
  const step = draftStep(read.value.page)
  if (step.kind === "none") return null
  const mayMerge = clashStep(read.value).kind !== "settled"
  return (
    <div className="building-strip" role="group" aria-label="Draft">
      <span>
        {draftName(step.draft)}{" "}
        <small role="status">
          {note ? (
            <NoteWords note={note} isRetriedBelow={step.kind === "open"} />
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
          disabled={isBusy(change)}
          onClick={() => press(step.publish)}
        >
          {change.kind === "unsure"
            ? "Try again"
            : isBusy(change)
              ? "Publishing…"
              : "Publish draft"}
        </Button>
      ) : mayMerge ? (
        <Button variant="tinted" size="28" onClick={onMerge}>
          Merge…
        </Button>
      ) : null}
    </div>
  )
}
