import { useCallback, useEffect, useReducer, useRef } from "react"
import { unanswered, type Answer } from "../application/ports"
import { nothingAsked, stepLatest, type Latest, type LatestEvent } from "../model/latest"

export interface Read<T> {
  readonly value: T | undefined
  readonly refused: Latest<T>["refused"]
  readonly isWaiting: boolean
  readonly again: () => void
}

export function useLatest<T>(
  question: string,
  read: () => Promise<Answer<T>>,
  at?: string,
): Read<T> {
  const [state, dispatch] = useReducer(
    (now: Latest<T>, event: LatestEvent<T>) => stepLatest(now, event),
    nothingAsked,
  )
  const asks = useRef(0)
  const again = useCallback(() => {
    const ask = ++asks.current
    dispatch({ kind: "asked", ask, question })
    void read()
      .catch(() => unanswered)
      .then((answer) =>
        dispatch(
          answer.ok
            ? { kind: "answered", ask, value: answer.value }
            : { kind: "refused", ask, why: answer.why },
        ),
      )
  }, [question, read])
  useEffect(() => again(), [again, at])
  return {
    value: state.shown?.value,
    refused: state.refused,
    isWaiting: state.isWaiting || state.question === null,
    again,
  }
}
