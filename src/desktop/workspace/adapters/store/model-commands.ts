import { fromSource, knownToSource } from "../../model/revision"
/** Deliberate model choices; a draft nobody picked for follows its channel's default. */
import {
  WorkspaceSourceError,
  WorkspaceModelError,
  failureReason,
  type Initiator,
  type WorkspaceSource,
} from "../../application/ports"
import {
  canChooseModel,
  entry,
  holdsOutboxEntry,
  sessionOf,
  viewSelection,
  type WorkspaceState,
} from "../../application/workspace-state"
import type { FailureDiagnostic, WorkspaceFailureReason } from "../../model/failure"
import { agentForProvider } from "../../../model/composer-options"
import {
  sameSelection,
  usableSelection,
  type ModelAttempt,
  type ModelSelection,
} from "../../model/model-choice"
import type { Transcript, TurnMessage } from "../../model/transcript"
import { listedNow } from "../../model/chat-place"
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
  const source = entry(state.transcripts, sessionId)
  // A model still to be asked for waits for this window's own access change
  // too, which the source cannot say is on its way until it answers.
  const applying =
    !!entry(state.stagedModels, sessionId) || modelUnsettled(state, sessionId)
  return (
    modelRequesting(state, sessionId) ||
    source?.modelControl?.pending?.status === "changing" ||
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
  return choice?.state === "unknown"
}

export function modelRequesting(state: WorkspaceState, sessionId: string): boolean {
  const choice = entry(state.modelChoices, sessionId)
  const source = entry(state.transcripts, sessionId)
  return (
    choice?.state === "asking" ||
    choice?.state === "refreshing" ||
    !!source?.access?.changing
  )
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

export function selectionForMessage(
  state: WorkspaceState,
  sessionId: string,
  model: ModelRef,
): ModelSelection | undefined {
  const session = sessionOf(state, sessionId)
  if (!session || !knownToSource(session)) return undefined
  const view = entry(state.transcripts, sessionId)
  const agent =
    view?.model && sameModel(view.model, model)
      ? view.agent
      : agentForProvider(model.provider)
  return agent ? { agent, modelId: model.modelId } : undefined
}

function usableSnapshot(
  transcript: Transcript | undefined,
  sessionId: string,
): transcript is Transcript {
  return (
    !!transcript &&
    transcript.sessionId === sessionId &&
    fromSource(transcript) &&
    usableSelection(transcript.agent, transcript.model)
  )
}

export function acceptSelection(
  sessionId: string,
  transcript: Transcript,
): WorkspaceCommand {
  return (dispatch, getState) => {
    if (!usableSnapshot(transcript, sessionId))
      throw new WorkspaceSourceError("unavailable")
    dispatch(workspaceActions.transcriptLoaded({ transcript }))
    const latest = entry(getState().workspace.transcripts, sessionId)
    if (!usableSnapshot(latest, sessionId) || latest.revision < transcript.revision)
      throw new WorkspaceSourceError("unavailable")
  }
}

export async function transcriptNow(
  workspace: Pick<WorkspaceSource, "transcript">,
  now: () => string,
): Promise<Transcript> {
  for (;;) {
    const asked = now()
    try {
      const transcript = await workspace.transcript(asked, "fresh")
      if (asked === now()) return transcript
    } catch (error) {
      if (asked === now()) throw error
    }
  }
}

export function retryModelRefresh(
  givenId: string,
  message?: TurnMessage,
): WorkspaceCommand<Promise<boolean>> {
  return async (dispatch, getState, { workspace }) => {
    const now = () => listedNow(getState().workspace.listedAs, givenId)
    const choice = () => entry(getState().workspace.modelChoices, now())
    if (choice()?.state !== "refresh-required") return false
    dispatch(
      workspaceActions.modelRefreshChanged({ sessionId: now(), state: "refreshing" }),
    )
    const active = choice()
    if (active?.state !== "refreshing") return false
    const held = () =>
      choice() === active &&
      (!message || holdsOutboxEntry(getState().workspace, givenId, message))
    try {
      const transcript = await transcriptNow(workspace, now)
      if (!held()) return false
      dispatch(acceptSelection(now(), transcript))
      if (!held()) return false
      dispatch(
        workspaceActions.modelChoiceCleared({
          sessionId: now(),
          messageId: active.messageId,
          requestId: active.attempt.requestId,
        }),
      )
      return true
    } catch {
      return false
    } finally {
      if (choice() === active)
        dispatch(
          workspaceActions.modelRefreshChanged({
            sessionId: now(),
            state: "refresh-required",
          }),
        )
    }
  }
}

type StagedModelOutcome =
  | { readonly state: "ready" }
  | { readonly state: "waiting"; readonly afterRevision: number }
  | {
      readonly state: "selection" | "refresh"
      readonly reason: WorkspaceFailureReason
      readonly diagnostic?: FailureDiagnostic
    }

export function applyStagedModel(
  givenId: string,
  message: TurnMessage,
  model: ModelRef,
  initiator: Initiator,
): WorkspaceCommand<Promise<StagedModelOutcome | null>> {
  return async (dispatch, getState, { workspace, newId }) => {
    const now = () => listedNow(getState().workspace.listedAs, givenId)
    const state = getState().workspace
    const sessionId = now()
    const session = sessionOf(state, sessionId)
    const selection = message.selection
    if (!session || !holdsOutboxEntry(state, sessionId, message)) return null
    if (!selection) return { state: "ready" }
    const pick = entry(state.stagedModels, sessionId)
    const settlePick = () => {
      if (pick === model && entry(getState().workspace.stagedModels, now()) === pick)
        dispatch(workspaceActions.stagedModelSettled({ sessionId: now(), model }))
    }
    const priorChoice = entry(state.modelChoices, sessionId)
    const current = viewSelection(state, sessionId)
    if (priorChoice?.state === "refresh-required")
      return { state: "selection", reason: "unavailable" }
    if (message.selectionIntent !== "pick" && message.selectionIntent !== "retry") {
      if (!current) return { state: "selection", reason: "unavailable" }
      if (sameSelection(current, selection)) return { state: "ready" }
      return {
        state: "selection",
        reason: "not-supported",
        diagnostic: {
          code: "selection_changed",
          message: "The current selection differs from this message’s target.",
        },
      }
    }
    if (
      !message.attempt &&
      !modelUnsettled(state, sessionId) &&
      current &&
      sameSelection(current, selection)
    ) {
      settlePick()
      return { state: "ready" }
    }
    if (
      modelRequesting(state, sessionId) ||
      entry(state.accessChoices, sessionId)?.state === "changing"
    )
      return { state: "selection", reason: "unavailable" }
    const source = entry(state.transcripts, sessionId)
    const prior = source?.access?.mode
    const attempt: ModelAttempt =
      message.attempt ??
      (priorChoice?.state === "unknown" && sameSelection(priorChoice.selection, selection)
        ? priorChoice.attempt
        : {
            requestId: newId(),
            method: current?.agent === selection.agent ? "setModel" : "switchAgent",
          })
    const { requestId } = attempt
    const messageId = message.id
    const choice = { messageId, model, selection, attempt, state: "asking" as const }
    const stillHeld = () => {
      const current = getState().workspace
      const asking = entry(current.modelChoices, now())
      return (
        asking === choice &&
        entry(current.outbox, now())?.some(
          (row) =>
            row.id === messageId &&
            row.selection === selection &&
            row.delivery?.state === "sending" &&
            row.attempt === attempt,
        ) === true
      )
    }
    const retire = () => {
      if (entry(getState().workspace.modelChoices, now()) === choice)
        dispatch(
          workspaceActions.modelChoiceCleared({ sessionId: now(), requestId, messageId }),
        )
      return null
    }
    dispatch(
      workspaceActions.modelChoiceAsked({
        sessionId,
        choice,
      }),
    )
    try {
      if (!stillHeld()) return retire()
      const receipt = await workspace.setModel(sessionId, selection, attempt, initiator)
      if (!stillHeld()) return retire()
      if (receipt.requestId !== requestId || receipt.model !== selection.modelId)
        throw new WorkspaceSourceError("unavailable")
      if (prior && prior !== "ask" && receipt.approvalMode === "ask")
        dispatch(workspaceActions.askConfirmed({ sessionId: now() }))
    } catch (error) {
      if (!stillHeld()) return retire()
      const reason = failureReason(error)
      const diagnostic =
        error instanceof WorkspaceSourceError ? error.diagnostic : undefined
      const code = diagnostic?.code
      const waiting = code === "turn_running"
      const refused = error instanceof WorkspaceModelError && !error.uncertain && !waiting
      if (refused) settlePick()
      dispatch(
        workspaceActions.modelChoiceSettled({
          sessionId: now(),
          choice: {
            ...choice,
            state: refused ? "refused" : "unknown",
            reason,
            code,
          },
        }),
      )
      if (waiting) return { state: "waiting", afterRevision: source?.revision ?? 0 }
      return { state: "selection", reason, diagnostic }
    }
    if (!stillHeld()) return retire()
    try {
      const transcript = await transcriptNow(workspace, now)
      if (!stillHeld()) return retire()
      dispatch(acceptSelection(now(), transcript))
    } catch (error) {
      if (!stillHeld()) return retire()
      settlePick()
      dispatch(
        workspaceActions.modelChoiceSettled({
          sessionId: now(),
          choice: { ...choice, state: "refresh-required" },
        }),
      )
      return {
        state: "refresh",
        reason: failureReason(error),
        diagnostic: {
          code: "model_refresh_failed",
          message: "The model changed, but the current selection couldn’t be read.",
        },
      }
    }
    if (!stillHeld()) return retire()
    settlePick()
    dispatch(
      workspaceActions.modelChoiceSettled({
        sessionId: now(),
        choice: { ...choice, state: "confirmed" },
      }),
    )
    return { state: "ready" }
  }
}
