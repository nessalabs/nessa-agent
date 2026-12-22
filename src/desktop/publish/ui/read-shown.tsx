import type { ReactNode } from "react"
import { refusalOf } from "../../cloud"
import type { CloudRefusal } from "../../cloud/model/refusal"
import type { Shown } from "../../teams/model/team-reads"
import { refusalWords } from "./refusal-words"
import "./publish.css"

const unanswered: readonly CloudRefusal["kind"][] = [
  "unanswered",
  "malformed",
  "unavailable",
]

function failedWords(refusal: CloudRefusal): string {
  return unanswered.includes(refusal.kind)
    ? "Nessa Cloud didn’t answer."
    : refusalWords(refusal)
}

export function ReadFailed({ error, retry }: { error: unknown; retry: () => void }) {
  return (
    <div className="publish-problem" role="status">
      <span>{failedWords(refusalOf(error))}</span>
      <button type="button" className="publish-text" onClick={retry}>
        Try again
      </button>
    </div>
  )
}

export function ReadShown<T>({
  read,
  children,
}: {
  read: Shown<T>
  children: (value: T) => ReactNode
}) {
  if (read.kind === "reading")
    return (
      <p className="publish-lead" role="status">
        Loading…
      </p>
    )
  if (read.kind === "failed") return <ReadFailed error={read.error} retry={read.retry} />
  return (
    <>
      {children(read.value)}
      {read.stale ? (
        <ReadFailed error={read.stale.error} retry={read.stale.retry} />
      ) : null}
    </>
  )
}
