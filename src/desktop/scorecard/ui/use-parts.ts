import { useCallback, useReducer } from "react"
import { unanswered, type Answer } from "../application/ports"
import { beginParts, stepParts, type Parts, type PartsEvent } from "../model/parts"
import type { Part } from "../model/scorecard"

export interface ShownParts<T> {
  readonly items: readonly T[]
  readonly left: number
  readonly state: Parts<T>["state"]
  readonly onMore: () => void
}

export function useParts<T>(
  first: Part<T>,
  readMore: (cursor: string) => Promise<Answer<Part<T>>>,
): ShownParts<T> {
  const [state, dispatch] = useReducer(
    (now: Parts<T>, event: PartsEvent<T>) => stepParts(now, event),
    first,
    beginParts,
  )
  if (state.first !== first) dispatch({ kind: "began", first })
  const cursor = state.more?.cursor
  const isWaiting = state.state === "waiting"
  const onMore = useCallback(() => {
    if (cursor === undefined || isWaiting) return
    dispatch({ kind: "asked" })
    void readMore(cursor)
      .catch(() => unanswered)
      .then((answer) =>
        dispatch(
          answer.ok
            ? { kind: "answered", first, cursor, part: answer.value }
            : { kind: "refused", first, cursor },
        ),
      )
  }, [cursor, first, isWaiting, readMore])
  return { items: state.items, left: state.more?.left ?? 0, state: state.state, onMore }
}
