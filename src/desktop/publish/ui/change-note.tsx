import { maySend } from "../../cloud"
import { ReadFailed } from "./read-shown"
import { lostWords, refusalWords } from "./refusal-words"
import type { Sharing } from "./use-sharing"

export function isBusy({ change }: Pick<Sharing, "change">): boolean {
  return !maySend(change)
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
      <span>
        {change.change.kind === "delete"
          ? lostWords(change.change)
          : refusalWords({ kind: "unanswered" })}
      </span>
      <button type="button" className="publish-text" onClick={onRetry}>
        Try again
      </button>
      <button type="button" className="publish-text" onClick={onAside}>
        See what’s there now
      </button>
    </div>
  )
}

export function SharingNote({
  sharing,
  onAside = sharing.dismiss,
  staleShown = false,
}: {
  sharing: Sharing
  staleShown?: boolean
  onAside?: () => void
}) {
  const { read, change, retry } = sharing
  const stale = read.kind === "read" ? read.stale : undefined
  return (
    <>
      <ChangeNote change={change} onRetry={retry} onAside={onAside} />
      {stale && !staleShown && change.kind !== "unsure" ? (
        <ReadFailed error={stale.error} retry={stale.retry} />
      ) : null}
    </>
  )
}
