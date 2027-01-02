import { useEffect, useState } from "react"
import { useElapsed, useNow } from "../../../clock"

const slowMs = 15_000
const lookMs = 5_000

export function useIsSlow(isStarting: boolean): boolean {
  const elapsed = useElapsed()
  const [since, setSince] = useState<number>()
  useEffect(() => {
    setSince(isStarting ? elapsed() : undefined)
  }, [isStarting, elapsed])
  useNow(lookMs, isStarting)
  return isStarting && since !== undefined && elapsed() - since >= slowMs
}
