import { useCallback, useEffect } from "react"
import { withCode } from "../../cloud/ui/code-toast"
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
    case "changed_since":
      return "It changed since you looked. Look again, then try once more."
    case "limit_reached":
      if (refusal.limit === "library")
        return "There’s no room for more folders. Delete some first."
      if (refusal.limit === "artifact_storage")
        return "There’s no room for more artifacts. Delete some first."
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
  titleOf: (change: C) => string,
): (change: C, run: () => Promise<void>) => Promise<void> {
  const raise = useRaiseFailure()
  const resolve = useResolveFailure()
  return useCallback(
    async (change, run) => {
      resolve(key)
      try {
        await run()
      } catch (error) {
        const refusal = refusalOf(error)
        raise(
          withCode({ key, title: titleOf(change), body: refusalWords(refusal) }, refusal),
        )
        throw error
      }
    },
    [key, titleOf, raise, resolve],
  )
}

export function useSettled<C>(change: HeldChange<C>, settle: () => void) {
  useEffect(() => {
    if (change.kind === "refused" || change.kind === "unsure") settle()
  }, [change, settle])
}
