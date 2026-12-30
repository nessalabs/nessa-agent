import { useCallback, useRef, useState } from "react"
import type { Ended } from "../application/give-key"
import type { SecretRefusal } from "../model/secret-step"

export interface Refused {
  readonly what: string
  readonly why: SecretRefusal
}

export function useOneAtATime() {
  const going = useRef(false)
  const [doing, setDoing] = useState<string>()
  const [refused, setRefused] = useState<Refused>()
  const act = useCallback(async (what: string, work: () => Promise<Ended>) => {
    if (going.current) return false
    going.current = true
    setDoing(what)
    setRefused(undefined)
    const why = await work().catch((): Ended => "unanswered")
    going.current = false
    setDoing(undefined)
    if (why !== undefined && why !== "closed") setRefused({ what, why })
    return why === undefined
  }, [])
  return { act, doing, refused }
}
