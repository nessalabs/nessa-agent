import { knownToSource } from "../../model/revision"
/** Deliberate model choices; a draft nobody picked for follows its channel's default. */
import {
  WorkspaceSourceError,
  WorkspaceModelError,
  failureReason,
} from "../../application/ports"
import {
  canChooseModel,
  entry,
  holdsOutboxEntry,
  modelForNextTurn,
  sessionOf,
  type WorkspaceState,
} from "../../application/workspace-state"
import type { FailureDiagnostic, WorkspaceFailureReason } from "../../model/failure"
import type { TurnMessage } from "../../model/transcript"
import { sameModel, type ModelRef } from "../../model/workspace-index"
import type { WorkspaceCommand } from "./commands"
import { workspaceActions } from "./slice"

/**
 * Whether a model or access change is on its way, so a send waits: one this
 * window is asking, an access change the source holds, or a model control the
 * source is making now (`changing`), which ends by itself. A model change the
 * source left unconfirmed (`recovery_required`) does not hold a send: nothing
 * settles it until something asks, and the source settles it before it takes
 * the message (`recover_model_change` ahead of every submission), or refuses
 * the message, which then says why and offers Retry. Holding the send for it
 * waited on a settle nobody asked for, so the chat could never send again.
 * A change this window asked for that settled unconfirmed does not hold a
 * send either: the send asks again first (`modelUnsettled`,
 * `applyStagedModel`).
 */
export function modelChanging(state: WorkspaceState, sessionId: string): boolean {
  const choice = entry(state.modelChoices, sessionId)
  const source = entry(state.transcripts, sessionId)
  // A model still to be asked for waits for this window's own access change
  // too, which the source cannot say is on its way until it answers.
  const applying =
    !!entry(state.stagedModels, sessionId) || modelUnsettled(state, sessionId)
  return (
    choice?.state === "asking" ||
    source?.modelControl?.pending?.status === "changing" ||
    !!source?.access?.changing ||
    (applying && entry(state.accessChoices, sessionId)?.state === "changing")
  )
}

/**
 * Whether a model change this window asked for settled unconfirmed. The
 * next send then asks for the model the picker shows before it goes, so no
 * message goes out on a model nobody confirmed.
 */
export function modelUnsettled(state: WorkspaceState, sessionId: string): boolean {
  const choice = entry(state.modelChoices, sessionId)
  return choice?.state === "acknowledged" || choice?.state === "recovery_required"
}

/** Only an active local call or access change holds another deliberate pick.
 * Recovery-required picks first reconcile in the source, as the next send asks.
 */
export function modelRequesting(state: WorkspaceState, sessionId: string): boolean {
  const choice = entry(state.modelChoices, sessionId)
  const source = entry(state.transcripts, sessionId)
  return choice?.state === "asking" || !!source?.access?.changing
}

/**
 * A model picked in a session's composer: a draft starts on it; an
 * established session only stages it, and its next message applies it
 * (`applyStagedModel`). Picking its own model again takes the pick back.
 */
export function changeModel({
  sessionId,
  model,
}: {
  sessionId: string
  model: ModelRef
}): WorkspaceCommand {
  const target = { provider: model.provider, modelId: model.modelId }
  return (dispatch, getState) => {
    if (!canChooseModel(getState().workspace, sessionId)) return
    dispatch(workspaceActions.chooseModel({ sessionId, model: target }))
  }
}

/**
 * What applying a session's staged pick came to: the model its next message
 * is sent with, or why it is not sent.
 */
export type StagedModelOutcome =
  | { readonly applied: true; readonly model: ModelRef }
  | {
      readonly applied: false
      readonly reason: WorkspaceFailureReason
      readonly diagnostic?: FailureDiagnostic
    }

/**
 * Asks the source for the model staged in a session's composer, on the way
 * to sending its next message: the same-provider control or, for another
 * provider, the switch to its agent (`gateway-source.ts`). With nothing
 * staged, an unsettled model (`modelUnsettled`) is asked for again as shown,
 * which the source reconciles before it answers. Only a change the
 * source confirmed lets the message go, on the model it now runs, and the
 * pick is then made. One the source refused outright is dropped, so the
 * picker shows the model the session still runs; one not known either way
 * stays, so sending again checks it. With nothing staged and nothing
 * unsettled it asks nothing.
 */
export function applyStagedModel(
  sessionId: string,
  message: TurnMessage,
): WorkspaceCommand<Promise<StagedModelOutcome>> {
  return async (dispatch, getState, { workspace, newId }) => {
    const state = getState().workspace
    const session = sessionOf(state, sessionId)
    const target = modelForNextTurn(state, sessionId)
    const stillHeld = () => holdsOutboxEntry(getState().workspace, sessionId, message)
    if (!session || !target || !stillHeld())
      return { applied: false, reason: "unknown-session" }
    const pick = entry(state.stagedModels, sessionId)
    const stillPicked = () => entry(getState().workspace.stagedModels, sessionId) === pick
    const settlePick = () => {
      if (pick && stillPicked())
        dispatch(workspaceActions.stagedModelSettled({ sessionId, model: target }))
    }
    if (!knownToSource(session) || (!pick && !modelUnsettled(state, sessionId)))
      return { applied: true, model: target }
    // Picked what the chat already runs (another client moved it there
    // meanwhile), with nothing unsettled: made, and nothing to ask.
    if (sameModel(target, session.model) && !modelUnsettled(state, sessionId)) {
      settlePick()
      return { applied: true, model: target }
    }
    if (
      modelRequesting(state, sessionId) ||
      entry(state.accessChoices, sessionId)?.state === "changing"
    )
      return { applied: false, reason: "unavailable" }
    const prior = entry(state.transcripts, sessionId)?.access?.mode
    const requestId = newId()
    if (!stillHeld() || !stillPicked()) return { applied: false, reason: "unavailable" }
    const choice = { requestId, model: target }
    const retire = (): StagedModelOutcome => {
      dispatch(workspaceActions.modelChoiceCleared({ sessionId, requestId }))
      return { applied: false, reason: "unknown-session" }
    }
    dispatch(
      workspaceActions.modelChoiceAsked({
        sessionId,
        choice: { ...choice, state: "asking" },
      }),
    )
    try {
      if (!stillHeld()) return retire()
      const receipt = await workspace.setModel(sessionId, target, requestId, "person")
      if (!stillHeld()) return retire()
      if (receipt.requestId !== requestId || receipt.model !== target.modelId)
        throw new WorkspaceSourceError("unavailable")
      if (receipt.sourceReconciled) {
        dispatch(workspaceActions.modelChoiceCleared({ sessionId, requestId }))
        // Reconciled is a settled frame, not this target: another client may
        // have moved the chat on meanwhile. Only the model the source now
        // says it runs is sent on; another keeps the pick for the next send.
        const running = sessionOf(getState().workspace, sessionId)?.model
        if (!stillHeld() || !running || !sameModel(running, target))
          return { applied: false, reason: "unavailable" }
        settlePick()
        // The new model is not offered at the chat's access here, so the
        // agent stepped it down to Ask in the same change: the shield
        // says so (`steppedAccess`).
        if (stillHeld() && prior && prior !== "ask" && receipt.approvalMode === "ask")
          dispatch(workspaceActions.accessStepped({ sessionId, from: prior }))
        return { applied: true, model: target }
      }
      dispatch(
        workspaceActions.modelChoiceSettled({
          sessionId,
          choice: { ...choice, state: "acknowledged" },
        }),
      )
      return { applied: false, reason: "unavailable" }
    } catch (error) {
      if (!stillHeld()) return retire()
      const reason = failureReason(error)
      const refused = error instanceof WorkspaceModelError && !error.uncertain
      if (refused) settlePick()
      const code =
        error instanceof WorkspaceSourceError ? error.diagnostic?.code : undefined
      dispatch(
        workspaceActions.modelChoiceSettled({
          sessionId,
          choice: {
            ...choice,
            state: refused ? "refused" : "recovery_required",
            reason,
            ...(code ? { code } : {}),
          },
        }),
      )
      return {
        applied: false,
        reason,
        ...(error instanceof WorkspaceSourceError && error.diagnostic
          ? { diagnostic: error.diagnostic }
          : {}),
      }
    }
  }
}
