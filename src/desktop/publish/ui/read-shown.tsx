import type { ReactNode } from "react"
import { refusalOf } from "../../cloud"
import { mayHaveHappened, type CloudRefusal } from "../../cloud/model/refusal"
import type { Shown } from "../../teams/model/team-reads"
import { ErrorCode } from "./error-code"
import { refusalWords } from "./refusal-words"
import { TryAgain } from "./try-again"
import "./publish.css"

function failedWords(refusal: CloudRefusal): string {
  return mayHaveHappened(refusal) ? "Nessa Cloud didn’t answer." : refusalWords(refusal)
}

export function ReadFailed({ error, retry }: { error: unknown; retry: () => void }) {
  const refusal = refusalOf(error)
  return (
    <div className="publish-problem" role="status">
      <span>{failedWords(refusal)}</span>
      <TryAgain refusal={refusal} onAgain={retry} />
      <ErrorCode refusal={refusal} />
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
