import { useCallback, useEffect, useReducer, useRef } from "react"
import { channelFailure } from "../../application/ports"
import { readStepAgents, setStepAgents } from "../../adapters/store/commands"
import { useWorkspaceDispatch } from "../../adapters/store/hooks"
import {
  readingStepAgents,
  stepAgentsReducer,
  type StepAgentsState,
  type StepChange,
} from "../../model/step-agents"

export interface StepAgentsInHand {
  readonly state: StepAgentsState
  readonly read: () => Promise<void>
  readonly save: (change: StepChange) => void
}

/**
 * Who does each step of `channelId`, and the picks still being saved. The
 * settings window holds it, so a pick made on one page is still there after a
 * look at another. It is read once `wanted`.
 */
export function useStepAgents(channelId: string, wanted: boolean): StepAgentsInHand {
  const dispatch = useWorkspaceDispatch()
  const [state, step] = useReducer(stepAgentsReducer, readingStepAgents)
  const saves = useRef({ seq: 0, last: Promise.resolve() })

  const read = useCallback(async () => {
    step({ type: "asked" })
    try {
      step({ type: "answered", agents: await dispatch(readStepAgents(channelId)) })
    } catch (error) {
      channelFailure(error)
      step({ type: "unanswered" })
    }
  }, [dispatch, channelId])
  useEffect(() => {
    if (wanted) void read()
  }, [wanted, read])

  const save = (change: StepChange) => {
    const seq = (saves.current.seq += 1)
    step({ type: "pick", seq, change })
    saves.current.last = saves.current.last.then(async () => {
      try {
        const agents = await dispatch(setStepAgents(channelId, change))
        step({ type: "saved", seq, agents })
      } catch (error) {
        const reason = channelFailure(error)
        const failure =
          reason === "invalid" || reason === "not_allowed" ? reason : "unavailable"
        step({ type: "refused", seq, failure })
        await read()
      }
    })
  }
  return { state, read, save }
}
