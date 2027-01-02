import { useLayoutEffect, useRef, useState } from "react"
import { useVisibilityPoll } from "../../../clock"
import { seenAt, type Side } from "../model/fold"
import { folds } from "../model/glide"
import type { Folding } from "./use-fold"
import { useGlide } from "./use-glide"

const lookMs = 500
const restLooks = 2

export interface SeenFold {
  readonly degrees: number
  readonly isAtRest: boolean
}

export function useSeenFold(
  { degrees, isMoving, isSettled }: Pick<Folding, "degrees" | "isMoving" | "isSettled">,
  lit: Side | undefined,
): SeenFold {
  const [restingAt, setRestingAt] = useState<number>()
  const looks = useRef({ degrees, same: 0 })
  const isAtRest = isSettled && restingAt === degrees
  const nearest = lit === undefined || !isAtRest ? degrees : seenAt(degrees, lit)
  const seen = useGlide(nearest, folds, isMoving)
  useVisibilityPoll({
    enabled: isSettled && !isAtRest,
    intervalMs: lookMs,
    refreshOnVisible: false,
    onPoll: () => {
      const before = looks.current
      const same = before.degrees === degrees ? before.same + 1 : 1
      looks.current = { degrees, same }
      if (same >= restLooks) setRestingAt(degrees)
    },
  })
  useLayoutEffect(() => {
    if (isAtRest) return
    setRestingAt(undefined)
    looks.current = { degrees, same: 0 }
  }, [isAtRest, isSettled, degrees])
  return { degrees: seen, isAtRest }
}
