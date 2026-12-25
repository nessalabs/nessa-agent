import { errorCode } from "@nessa/client/internal"
import { CopyErrorDetails } from "../../ui/copy-error-details"
import "./error-code.css"

export function ErrorCode({ runId }: { runId: string | undefined }) {
  if (runId === undefined) return null
  const code = errorCode(runId)
  return (
    <small className="cloud-error-code">
      Error code <code>{code}</code>
      <CopyErrorDetails details={code} label="Copy error code" />
    </small>
  )
}
