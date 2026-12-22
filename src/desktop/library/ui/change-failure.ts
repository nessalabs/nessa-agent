import { useEffect } from "react"
import { refusalOf, type CloudRefusal } from "../../cloud/model/refusal"
import type { Shown } from "../../teams/model/team-reads"
import type { HeldChange } from "../../cloud/model/held"
import { useRaiseFailure, useResolveFailure } from "../../toasts"

export function refusalWords(refusal: CloudRefusal): string {
  switch (refusal.kind) {
    case "offline":
      return "You’re offline. Try again when you’re back."
    case "unanswered":
    case "malformed":
      return "Nessa didn’t hear back, so it may have worked. Check before you try again."
    case "locked":
      return "Unlock your Nessa vault first."
    case "signed_out":
      return "Sign in to Nessa first."
    case "limit_reached":
      return "You’ve reached your plan’s limit."
    case "gone":
      return "It isn’t there any more."
    case "not_allowed":
      return "That isn’t allowed here."
    default:
      return "Try again in a moment."
  }
}

export function readFailure(read: Shown<unknown>): "absent" | "failed" | undefined {
  const failed = read.kind === "read" ? read.stale : read
  if (failed === undefined || !("error" in failed)) return undefined
  return refusalOf(failed.error).kind === "not_available" ? "absent" : "failed"
}

export function useChangeFailure<C>(
  key: string,
  change: HeldChange<C>,
  titleOf: (change: C) => string,
  settle: () => void,
) {
  const raise = useRaiseFailure()
  const resolve = useResolveFailure()
  useEffect(() => {
    if (change.kind === "sending") resolve(key)
    if (change.kind !== "refused" && change.kind !== "unsure") return
    raise({ key, title: titleOf(change.change), body: refusalWords(change.refusal) })
    settle()
  }, [change, key, titleOf, raise, resolve, settle])
}
