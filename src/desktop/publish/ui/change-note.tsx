import { refusalWords } from "./refusal-words"
import type { Sharing } from "./use-sharing"

export function isBusy({ change }: Pick<Sharing, "change">): boolean {
  return (
    change.kind === "sending" || change.kind === "unsure" || change.kind === "confirming"
  )
}

export function isMoving({ change }: Pick<Sharing, "change">): boolean {
  return change.kind === "sending" || change.kind === "confirming"
}

export function ChangeNote({
  change,
  onRetry,
  onAside,
}: {
  change: Sharing["change"]
  onRetry: () => void
  onAside: () => void
}) {
  if (change.kind === "refused")
    return (
      <p className="publish-problem" role="alert">
        {refusalWords(change.refusal)}
      </p>
    )
  if (change.kind !== "unsure") return null
  return (
    <div className="publish-problem" role="alert">
      <span>Nessa Cloud didn’t answer, so this may or may not have gone through.</span>
      <button type="button" className="publish-text" onClick={onRetry}>
        Try again
      </button>
      <button type="button" className="publish-text" onClick={onAside}>
        See what’s there now
      </button>
    </div>
  )
}
