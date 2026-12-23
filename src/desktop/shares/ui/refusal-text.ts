import { NessaRpcError, ShareErrorCode } from "@nessa/client/internal"

const retry = "That didn't go through. Try again."

const texts: Readonly<Record<ShareErrorCode, string>> = {
  invalid_request: "That can't be shared like that. Pick an end date after today.",
  share_not_found: "That isn't there any more.",
  share_subject_not_found: "That person or team isn't in this organization any more.",
  share_changed: "Someone changed this share just now. Here it is as it stands.",
  share_capacity: "This is shared with as many people as it can be.",
  share_store_unavailable: retry,
}

/** The words for a refused share change, by the gateway's code. */
export function shareRefusalText(error: unknown): string {
  if (!(error instanceof NessaRpcError)) return retry
  if (error.code === "forbidden") return "Only someone in the owning team can share it."
  return Object.hasOwn(texts, error.code) ? texts[error.code as ShareErrorCode] : retry
}

/** Whether a refusal means the share moved under the window, so it reads again. */
export function shareChanged(error: unknown): boolean {
  return error instanceof NessaRpcError && error.code === ShareErrorCode.ShareChanged
}
