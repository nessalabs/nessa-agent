import { fromSource, knownToSource } from "../../model/revision"
import {
  WorkspaceSourceError,
  WorkspaceModelError,
  failureReason,
  type Initiator,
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
  makeModelChange,
  OtherModelAnswered,
  planModelChange,
  type ModelAnswer,
  type ModelPlan,
  type ModelSelection,
} from "../../../../chat-core"
import { usableSelection } from "../../model/model-choice"
import type { Transcript, TurnMessage } from "../../model/transcript"
import { sameModel, type ModelRef } from "../../model/workspace-index"
import type { WorkspaceCommand } from "./commands"
import { workspaceActions } from "./slice"

export function modelChanging(state: WorkspaceState, sessionId: string): boolean {
  const source = entry(state.transcripts, sessionId)
  const applying =
    !!entry(state.stagedModels, sessionId) || modelUnsettled(state, sessionId)
  return (
    modelRequesting(state, sessionId) ||
    source?.modelControl?.pending?.status === "changing" ||
    (applying && entry(state.accessChoices, sessionId)?.state === "changing")
  )
}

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

export function retryModelRefresh(
  sessionId: string,
  message?: TurnMessage,
): WorkspaceCommand<Promise<boolean>> {
  return async (dispatch, getState, { workspace }) => {
    const choice = () => entry(getState().workspace.modelChoices, sessionId)
    if (choice()?.state !== "refresh-required") return false
    dispatch(workspaceActions.modelRefreshChanged({ sessionId, state: "refreshing" }))
    const active = choice()
    if (active?.state !== "refreshing") return false
    const held = () =>
      choice() === active &&
      (!message || holdsOutboxEntry(getState().workspace, sessionId, message))
    try {
      const transcript = await workspace.transcript(sessionId, "fresh")
      if (!held()) return false
      dispatch(acceptSelection(sessionId, transcript))
      if (!held()) return false
      dispatch(
        workspaceActions.modelChoiceCleared({
          sessionId,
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
          workspaceActions.modelRefreshChanged({ sessionId, state: "refresh-required" }),
        )
    }
  }
}

interface ModelFailure {
  readonly reason: WorkspaceFailureReason
  readonly diagnostic?: FailureDiagnostic
}

type StagedModelOutcome =
  | { readonly state: "ready" }
  | { readonly state: "waiting"; readonly afterRevision: number }
  | ({ readonly state: "selection" | "refresh" } & ModelFailure)

const stopped: Record<Extract<ModelPlan, { step: "stop" }>["why"], StagedModelOutcome> = {
  unread: { state: "selection", reason: "unavailable" },
  changing: { state: "selection", reason: "unavailable" },
  "selection-changed": {
    state: "selection",
    reason: "not-supported",
    diagnostic: {
      code: "selection_changed",
      message: "The current selection differs from this message’s target.",
    },
  },
}

function explainFailure(error: unknown): ModelAnswer<ModelFailure> {
  const reason =
    error instanceof OtherModelAnswered ? "unavailable" : failureReason(error)
  const diagnostic = error instanceof WorkspaceSourceError ? error.diagnostic : undefined
  return {
    code: diagnostic?.code,
    uncertain: !(error instanceof WorkspaceModelError) || error.uncertain,
    failure: { reason, diagnostic },
  }
}

export function applyStagedModel(
  sessionId: string,
  message: TurnMessage,
  model: ModelRef,
  initiator: Initiator,
): WorkspaceCommand<Promise<StagedModelOutcome | null>> {
  return async (dispatch, getState, { workspace, newId }) => {
    const state = getState().workspace
    const session = sessionOf(state, sessionId)
    const selection = message.selection
    if (!session || !holdsOutboxEntry(state, sessionId, message)) return null
    if (!selection) return { state: "ready" }
    const pick = entry(state.stagedModels, sessionId)
    const settlePick = () => {
      if (pick === model && entry(getState().workspace.stagedModels, sessionId) === pick)
        dispatch(workspaceActions.stagedModelSettled({ sessionId, model }))
    }
    const priorChoice = entry(state.modelChoices, sessionId)
    const plan = planModelChange(
      {
        wanted: selection,
        intent: message.selectionIntent,
        attempt: message.attempt,
        current: viewSelection(state, sessionId),
        unread: priorChoice?.state === "refresh-required",
        unknown: priorChoice?.state === "unknown" ? priorChoice : undefined,
        changing:
          modelRequesting(state, sessionId) ||
          entry(state.accessChoices, sessionId)?.state === "changing",
      },
      newId,
    )
    if (plan.step === "stop") return stopped[plan.why]
    if (plan.step === "send") {
      if (plan.settlesPick) settlePick()
      return { state: "ready" }
    }
    const { attempt } = plan
    const source = entry(state.transcripts, sessionId)
    const prior = source?.access?.mode
    const messageId = message.id
    const choice = { messageId, model, selection, attempt, state: "asking" as const }
    const held = () => {
      const current = getState().workspace
      return (
        entry(current.modelChoices, sessionId) === choice &&
        entry(current.outbox, sessionId)?.some(
          (row) =>
            row.id === messageId &&
            row.selection === selection &&
            row.delivery?.state === "sending" &&
            row.attempt === attempt,
        ) === true
      )
    }
    dispatch(workspaceActions.modelChoiceAsked({ sessionId, choice }))
    const result = await makeModelChange(choice, {
      held,
      ask: () => workspace.setModel(sessionId, selection, attempt, initiator),
      confirmed: (receipt) => {
        if (prior && prior !== "ask" && receipt.approvalMode === "ask")
          dispatch(workspaceActions.askConfirmed({ sessionId }))
      },
      readAgain: async () => {
        const transcript = await workspace.transcript(sessionId, "fresh")
        if (held()) dispatch(acceptSelection(sessionId, transcript))
      },
      explain: explainFailure,
    })
    if (result.state === "let-go" || !held()) {
      if (entry(getState().workspace.modelChoices, sessionId) === choice)
        dispatch(
          workspaceActions.modelChoiceCleared({
            sessionId,
            requestId: attempt.requestId,
            messageId,
          }),
        )
      return null
    }
    if (result.state === "confirmed" || result.state === "refresh-required") {
      settlePick()
      dispatch(
        workspaceActions.modelChoiceSettled({
          sessionId,
          choice: { ...choice, state: result.state },
        }),
      )
      if (result.state === "confirmed") return { state: "ready" }
      return {
        state: "refresh",
        reason: result.failure.reason,
        diagnostic: {
          code: "model_refresh_failed",
          message: "The model changed, but the current selection couldn’t be read.",
        },
      }
    }
    if (result.state === "refused") settlePick()
    dispatch(
      workspaceActions.modelChoiceSettled({
        sessionId,
        choice: {
          ...choice,
          state: result.state === "refused" ? "refused" : "unknown",
          reason: result.failure.reason,
          code: result.code,
        },
      }),
    )
    return result.state === "waiting"
      ? { state: "waiting", afterRevision: source?.revision ?? 0 }
      : { state: "selection", ...result.failure }
  }
}
