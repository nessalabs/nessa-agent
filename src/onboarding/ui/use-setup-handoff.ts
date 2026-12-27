import * as React from "react"
import {
  closeSetupWindow,
  finishSetupWindow,
  retrySetupRecord,
  revealSetupWindow,
  type SetupHandoff,
} from "../../host"
import {
  applySetupHandoff,
  createHandoffGate,
  type HandoffGate,
  handoffRejection,
  noSetupHandoff,
  shouldHandOver,
} from "../application/setup-handoff"
import { setupRecovery, type SetupRecovery } from "../application/setup-recovery"

export interface SetupHandoffCoordination {
  recovery: SetupRecovery | null
  closeFailed: boolean
  dialog: React.RefObject<HTMLDivElement | null>
  retry: () => void
  saveAgain: () => void
  close: () => void
}

export function useSetupHandoff(
  setupActive: boolean,
  completed: boolean,
  agent?: string,
): SetupHandoffCoordination {
  const [state, record] = React.useReducer(applySetupHandoff, noSetupHandoff)
  const dialog = React.useRef<HTMLDivElement>(null)
  const held = React.useRef<HandoffGate>(undefined)
  held.current ??= createHandoffGate()
  const gate = held.current

  React.useEffect(() => {
    void revealSetupWindow()
  }, [])

  React.useEffect(() => {
    if (!shouldHandOver(state, setupActive) || !gate.claim()) return
    const attempt = state.attempts + 1
    record({ type: "requested" })
    const settle = (outcome: SetupHandoff) => {
      gate.release()
      record({ type: "settled", attempt, outcome })
    }
    const call =
      state.resume === "record"
        ? retrySetupRecord(agent)
        : finishSetupWindow(completed, agent)
    void call.then(settle).catch((cause: unknown) => settle(handoffRejection(cause)))
  }, [state, setupActive, completed, agent, gate])

  const recovery = React.useMemo(() => setupRecovery(state.outcome), [state.outcome])

  React.useEffect(() => {
    if (recovery) dialog.current?.focus()
  }, [recovery])

  const retry = React.useCallback(() => record({ type: "retry" }), [])

  const saveAgain = React.useCallback(() => record({ type: "save-again" }), [])

  const close = React.useCallback(() => {
    void closeSetupWindow().then((close) => record({ type: "closed", close }))
  }, [])

  return { recovery, closeFailed: state.closeFailed, dialog, retry, saveAgain, close }
}
