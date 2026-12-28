import {
  failureReason,
  WorkspaceSourceError,
  type Initiator,
} from "../../application/ports"
import { accessAskedOfSource } from "../../application/usecases/access"
import type { AccessMode } from "../../model/access"
import { atWork } from "../../model/transcript"
import { entry } from "../../application/workspace-state"
import type { WorkspaceCommand } from "./commands"
import { workspaceActions } from "./slice"

const { accessChosen, accessChanging, accessQueued, accessTaken, accessRefused } =
  workspaceActions

export type AccessOutcome =
  "chosen" | "pending" | "taken" | "refused" | "queued" | "not-asked"

function askSource(
  sessionId: string,
  mode: AccessMode,
  initiator: Initiator,
  requeue = false,
): WorkspaceCommand<Promise<AccessOutcome>> {
  return async (dispatch, getState, { workspace }) => {
    dispatch(accessChanging({ sessionId, mode }))
    try {
      await workspace.setAccess(sessionId, mode, initiator)
      dispatch(accessTaken({ sessionId, mode }))
      return "taken"
    } catch (error) {
      const code =
        error instanceof WorkspaceSourceError ? error.diagnostic?.code : undefined
      dispatch(
        accessRefused({
          sessionId,
          mode,
          reason: failureReason(error),
          ...(code === undefined ? {} : { code }),
          requeue,
        }),
      )
      return entry(getState().workspace.accessChoices, sessionId)?.state === "pending"
        ? "pending"
        : "refused"
    }
  }
}

export function chooseAccess({
  sessionId,
  mode,
  initiator,
}: {
  sessionId: string
  mode: AccessMode
  initiator: Initiator
}): WorkspaceCommand<Promise<AccessOutcome>> {
  return async (dispatch, getState) => {
    const state = getState().workspace
    if (!accessAskedOfSource(state, sessionId)) {
      dispatch(accessChosen({ sessionId, mode }))
      return entry(getState().workspace.accessChoices, sessionId)?.mode === mode
        ? "chosen"
        : "not-asked"
    }
    if (entry(state.accessChoices, sessionId)?.state === "changing") {
      dispatch(accessQueued({ sessionId, mode }))
      return "queued"
    }
    return dispatch(
      askSource(sessionId, mode, initiator, atWork(entry(state.transcripts, sessionId))),
    )
  }
}

export function applyPendingAccess({
  sessionId,
  mode,
}: {
  sessionId: string
  mode: AccessMode
}): WorkspaceCommand<Promise<AccessOutcome>> {
  return async (dispatch, getState) => {
    const held = entry(getState().workspace.accessChoices, sessionId)
    if (held?.state !== "pending" || held.mode !== mode) return "not-asked"
    return dispatch(askSource(sessionId, mode, "person", true))
  }
}
