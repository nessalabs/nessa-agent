import { useCallback, useEffect, useReducer, useRef } from "react"
import { unanswered, type NextPart } from "../application/ports"
import { beginParts, stepParts, type Parts, type PartsEvent } from "../model/parts"
import { moreAtOnce, type After, type Part } from "../model/scorecard"

export interface ShownParts<T> {
  readonly items: readonly T[]
  readonly left: number
  readonly state: Parts<T>["state"]
  readonly onMore: () => void
}

export function useParts<T>(
  first: Part<T>,
  readMore: (after: After) => Promise<NextPart<T>>,
  onMoved: () => void,
): ShownParts<T> {
  const [state, dispatch] = useReducer(
    (now: Parts<T>, event: PartsEvent<T>) => stepParts(now, event),
    first,
    beginParts,
  )
  if (state.first !== first) dispatch({ kind: "began", first })
  const now = useRef({ first, onMoved })
  useEffect(() => {
    now.current = { first, onMoved }
  }, [first, onMoved])
  const cursor = state.more?.cursor
  const isWaiting = state.state === "waiting"
  const onMore = useCallback(() => {
    if (cursor === undefined || isWaiting) return
    dispatch({ kind: "asked" })
    void readMore({ cursor, limit: moreAtOnce })
      .catch(() => unanswered)
      .then((answer) => {
        dispatch(
          answer.ok
            ? { kind: "answered", first, cursor, part: answer.value }
            : { kind: "refused", first, cursor },
        )
        if (!answer.ok && answer.why === "moved" && now.current.first === first)
          now.current.onMoved()
      })
  }, [cursor, first, isWaiting, readMore])
  return { items: state.items, left: state.more?.left ?? 0, state: state.state, onMore }
}
