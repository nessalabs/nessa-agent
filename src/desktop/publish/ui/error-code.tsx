import { errorCode } from "@nessa/client"
import { runOf, type CloudRefusal } from "../../cloud/model/refusal"
import { CopyErrorDetails } from "../../ui/copy-error-details"

export function codeOf(refusal: CloudRefusal): string | undefined {
  const runId = runOf(refusal)
  return runId === undefined ? undefined : errorCode(runId)
}

export function ErrorCode({ refusal }: { refusal: CloudRefusal }) {
  const code = codeOf(refusal)
  if (code === undefined) return null
  return (
    <small className="publish-error-code">
      Error code <code>{code}</code>
      <CopyErrorDetails details={code} label="Copy error code" />
    </small>
  )
}
