import { useState } from "react"
import type { RuleAnswer } from "../../model/decision-insights"

export function useSaving<Failure extends string = Exclude<RuleAnswer, "done">>() {
  const [failure, setFailure] = useState<Failure | "unavailable">()
  const [busy, setBusy] = useState(false)
  const run = (
    promise: Promise<Failure | "done">,
    after?: () => void,
    stale?: () => void,
  ) => {
    setBusy(true)
    setFailure(undefined)
    promise.then(
      (answer) => {
        setBusy(false)
        if (answer === "done") after?.()
        else {
          setFailure(answer)
          if (answer === "stale") stale?.()
        }
      },
      () => {
        setBusy(false)
        setFailure("unavailable")
      },
    )
  }
  return { busy, failed: failure !== undefined, failure, run }
}
