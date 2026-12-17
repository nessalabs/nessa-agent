import { useCallback, useEffect, useReducer, useRef } from "react"
import { noRead, shownRead, teamReadReducer, type Shown } from "../model/team-reads"

export interface TeamReadStart {
  readonly onMount: boolean
}

export function useAnsweredTeamRead<T>(
  load: (() => Promise<T>) | undefined,
  key: string,
  start: TeamReadStart = { onMount: true },
): readonly [Shown<T>, () => void, () => Promise<void>] {
  const [state, dispatch] = useReducer(teamReadReducer<T>, undefined, () => noRead<T>())
  const asked = useRef(0)
  const latest = useRef({ load, key })
  latest.current = { load, key }
  const answered = useCallback((): Promise<void> => {
    const { load: read, key: readKey } = latest.current
    if (!read) return Promise.resolve()
    asked.current += 1
    const seq = asked.current
    dispatch({ type: "ask", key: readKey })
    return read().then(
      (value) => dispatch({ type: "answer", seq, value }),
      (error: unknown) => dispatch({ type: "fail", seq, error }),
    )
  }, [])
  const reread = useCallback(() => {
    void answered()
  }, [answered])
  const onMount = start.onMount
  useEffect(() => {
    if (onMount) reread()
  }, [reread, key, onMount])
  return [
    shownRead(state.key === key ? state : noRead<T>(), reread),
    reread,
    answered,
  ] as const
}

export function useTeamRead<T>(
  load: (() => Promise<T>) | undefined,
  key: string,
): readonly [Shown<T>, () => void] {
  const [shown, reread] = useAnsweredTeamRead(load, key)
  return [shown, reread] as const
}
