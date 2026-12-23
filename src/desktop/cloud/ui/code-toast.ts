import { errorCode } from "@nessa/client/internal"
import type { Failure } from "../../toasts/model/toasts"
import { runOf, type CloudRefusal } from "../model/refusal"

export function withCode(
  failure: Pick<Failure, "key" | "title"> & { readonly body: string },
  refusal: CloudRefusal,
): Failure {
  const runId = runOf(refusal)
  if (runId === undefined) return failure
  const code = errorCode(runId)
  return {
    ...failure,
    body: `${failure.body} Error code ${code}.`,
    details: code,
    copyLabel: "Copy error code",
  }
}
