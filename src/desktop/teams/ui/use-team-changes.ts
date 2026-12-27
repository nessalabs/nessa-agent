import { useEffect, useReducer, useRef, type ActionDispatch, type RefObject } from "react"
import { groupRefusal, personRefusal } from "@nessa/client/internal"
import { personName } from "../../../conversation"
import type { TeamPerson } from "../model/owner"
import {
  initialTeamPage,
  teamPageReducer,
  type TeamChange,
  type TeamPageEvent,
  type TeamPageState,
} from "../model/team-page"

export function useTeamChanges({
  onChange,
  restingFocus,
  renaming,
}: {
  onChange: (change: TeamChange) => Promise<void>
  restingFocus?: RefObject<HTMLElement | null>
  renaming?: string
}): {
  readonly state: TeamPageState
  readonly stateRef: RefObject<TeamPageState>
  readonly dispatch: ActionDispatch<[TeamPageEvent]>
  readonly returnTo: RefObject<HTMLElement | null>
} {
  const [state, dispatch] = useReducer(teamPageReducer, initialTeamPage, (initial) =>
    renaming === undefined
      ? initial
      : teamPageReducer(initial, { type: "rename", name: renaming }),
  )
  const stateRef = useRef(state)
  stateRef.current = state
  const sent = useRef(0)
  const returnTo = useRef<HTMLElement | null>(null)
  const wasIdle = useRef(true)

  useEffect(() => {
    const idle = state.kind === "idle"
    const settledBack = idle && !wasIdle.current
    wasIdle.current = idle
    if (!settledBack) return
    const timer = setTimeout(() => {
      const back = returnTo.current
      returnTo.current = null
      const at = document.activeElement
      if (at !== null && at !== document.body) return
      if (back?.isConnected) back.focus()
      else restingFocus?.current?.focus()
    }, 0)
    return () => clearTimeout(timer)
  }, [state.kind, restingFocus])

  useEffect(() => {
    if (state.kind !== "sending" || sent.current === state.seq) return
    sent.current = state.seq
    const seq = state.seq
    onChange(state.change).then(
      () => dispatch({ type: "settled", seq }),
      (error: unknown) =>
        dispatch({
          type: "refused",
          seq,
          code: groupRefusal(error) ?? personRefusal(error),
        }),
    )
  }, [state, onChange])

  return { state, stateRef, dispatch, returnTo }
}

export function withNameSent(
  people: readonly TeamPerson[],
  state: TeamPageState,
): readonly TeamPerson[] {
  if (state.kind !== "sending" || state.change.kind !== "name") return people
  const { principalId, name } = state.change
  return people.map((person) =>
    person.principalId === principalId
      ? { ...person, name: personName({ displayName: name }), displayName: name }
      : person,
  )
}
