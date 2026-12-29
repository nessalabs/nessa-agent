import { useCallback, useMemo } from "react"
import {
  composerAccessModeLabels,
  type ComposerAccessModeValue,
} from "@nessa-ui/react/composer-access-mode"
import { chooseAccess } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { useRememberedValue } from "../../adapters/store/remembered-session"
import {
  selectAccess,
  selectAccessNotice,
  selectConfirmedAsk,
  selectRefusedAccess,
} from "../../adapters/store/selectors"
import type { WorkspaceFailureReason } from "../../model/failure"
import type { ComposerAccess } from "../../../ui/composer"
import { failureCopy } from "../failure-copy"
import { accessFor, shieldFor } from "../../../ui/access-shield"

export function accessRefusalCopy(refusal: {
  readonly reason: WorkspaceFailureReason
  readonly code?: string
}): string {
  if (refusal.code === "turn_running")
    return "Access can’t change while the agent is working. Try again when it stops."
  if (refusal.code === "approval_mode_unavailable")
    return "This model doesn’t offer that access."
  return `Access didn’t change. ${failureCopy(refusal.reason)}`
}

export const confirmedAskCopy = `This chat uses ${composerAccessModeLabels[shieldFor("ask")]}.`

export const refusedAccessCopy = "Not on this model"

export function useComposerAccess(sessionId: string): ComposerAccess {
  const dispatch = useWorkspaceDispatch()
  const modeLive = useWorkspaceSelector((state) => selectAccess(state, sessionId))
  const saidLive = useWorkspaceSelector((state) => selectAccessNotice(state, sessionId))
  const mode = useRememberedValue(sessionId, modeLive)
  const said = useRememberedValue(sessionId, saidLive)
  const confirmedAskLive = useWorkspaceSelector((state) =>
    selectConfirmedAsk(state, sessionId),
  )
  const confirmedAsk = useRememberedValue(sessionId, confirmedAskLive)
  const refusedLive = useWorkspaceSelector((state) =>
    selectRefusedAccess(state, sessionId),
  )
  const refused = useRememberedValue(sessionId, refusedLive)
  const onChange = useCallback(
    (value: ComposerAccessModeValue) =>
      void dispatch(
        chooseAccess({ sessionId, mode: accessFor(value), initiator: "person" }),
      ),
    [dispatch, sessionId],
  )
  return useMemo(() => {
    const note: ComposerAccess["note"] =
      said?.state === "refused"
        ? { tone: "warning", text: accessRefusalCopy(said) }
        : confirmedAsk
          ? { tone: "neutral", text: confirmedAskCopy }
          : undefined
    const unavailable = Object.fromEntries(
      refused.map((each) => [shieldFor(each), refusedAccessCopy]),
    )
    return {
      value: shieldFor(mode),
      onChange,
      ...(refused.length ? { unavailable } : {}),
      ...(note ? { note } : {}),
    }
  }, [mode, onChange, said, confirmedAsk, refused])
}
