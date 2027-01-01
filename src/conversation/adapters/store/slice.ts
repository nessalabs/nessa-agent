import type { SubmissionDiagnostic } from "../../model"
import {
  canSendAgain,
  discardFailedTurn,
  restoreFailedTurn,
} from "../../application/usecases/send-draft"
import {
  prepareSubmission,
  preparedSubmissionFields,
  executionTargets,
  executionTargetConversation,
  permissionTargetConversation,
  permissionTargets,
  questionTargetConversation,
  captureQuestionChoices,
  type PreparedSubmission,
  type ExecutionTarget,
  type PermissionTarget,
  type QuestionTarget,
  type QuestionChoice,
  type SessionScreen,
} from "@nessa/client/internal"
import {
  type ApprovalMode,
  contentMessage,
  conversationHistoryEmpty,
  conversationSelectionOpen,
  MAX_SENT_PREVIEW_BYTES,
  messageFiles,
  storedImages,
  type CommandFailure,
  type Conversation,
  type ConversationSelection,
  type AttachmentResource,
  type HeldAccess,
  type MessageContent,
  type ReadFailure,
  type Turn,
  type UploadFailure,
  type UserTurn,
  type ViewPress,
} from "../../model"
import {
  createAsyncThunk,
  createSlice,
  type Draft,
  type GetThunkAPI,
  type PayloadAction,
  type ThunkDispatch,
  type UnknownAction,
} from "@reduxjs/toolkit"
import {
  heldWork,
  restoreHeldWork,
  stoppedTurns,
  type HeldWork,
} from "../../application/held-work"
import type { HeldEdits } from "../../application/message-edits"
import type { LocalTabs } from "../../application/local-tabs"
import { emptyLocalTabs } from "../../application/local-tabs"
import {
  beginSend,
  reattemptSend,
  sendWaitingTurn,
  declineReason,
  draftMessage,
  failSend,
  refusalReleasesImages,
  pressRefusalMessage,
  submissionRefusalMessage,
  type SendOutcome,
} from "../../application/usecases/send-draft"
import {
  declineAside,
  moveDraftAside,
  takeAside,
} from "../../application/usecases/send-aside"
import { commentOnQuote, removeQuote } from "../../application/usecases/draft-quotes"
import {
  makeModelChange,
  MODEL_UNCONFIRMED,
  modelRefusalText,
  planModelChange,
  sameSelection,
  type ModelAnswer,
  type ModelSelection,
} from "../../../chat-core"
import { agentChoice } from "../../../onboarding/model/onboarding"
import {
  runsOn,
  waitingTogether,
  type ModelAsked,
  type TurnModel,
} from "../../model/model-pick"
import { settleModel, takeBackWaiting } from "../../application/usecases/pick-model"
import { modelForSend, waitingMessageDue } from "../../application/queries/model-pick"
import { readyToSendAside } from "../../application/queries/ready-aside"
import { heldAccessDue, takesAccessPick } from "../../application/queries/access-pick"
import { keepsWorking } from "../../application/queries/keeps-working"
import { refusedPick } from "../../model/held-access"
import { addWordsToDraft } from "../../application/usecases/set-draft"
import type { AskedDecision } from "../../model/message-answer"
import { sendEffect } from "../../model/send-effect"
import { applyView } from "../../application/usecases/apply-view"
import { controlFailureMessage } from "../../application/usecases/control-failure"
import { boundSentPreviews } from "../../application/usecases/release-uploads"
import {
  AttachmentStagingError,
  ControlFailedError,
  ModelChangeFailedError,
  isNotAdmitted,
  SubmissionRefusedError,
  type ConversationEffects,
  type UploadChange,
  type UploadedFile,
} from "../../application/ports"
import type { ConversationView } from "../../application/view"
import {
  restoreConversationTabs,
  type SavedConversationTabs,
} from "../../application/saved-tabs"
import type { ControlTurn, ControlTurns } from "./control-turns"
export { createControlTurns } from "./control-turns"
import { localConversationGateway as gateway } from "../gateway/local"
import { forgetDeleted } from "../../application/usecases"
import { conversationDeleted } from "./history"
import {
  PreparedOperationTable,
  type PreparedOperation,
} from "./prepared-operation-table"

export type ThunkConfig = {
  state: { conversation: LocalTabs }
  extra: {
    conversation: ConversationEffects
    preparedOperations: PreparedOperationTable
    controlTurns: ControlTurns
    canChoosePaths: boolean
  }
}
export type SendDraftArg = {
  content: MessageContent
  id?: string
  retryTurnId?: string
  steering?: boolean
  besideDraft?: boolean
  leavesAsks?: boolean
  neverWaits?: boolean
  executionId?: string
  refused?: () => void
  answersAsk?: string
  asked?: AskedDecision
  press?: ViewPress
  screen?: SessionScreen
  connected?: boolean
}

export type PermissionAnswer = {
  readonly target: PermissionTarget
  readonly optionId?: string | undefined
}

async function givePermissionAnswer(
  effects: ConversationEffects,
  { target, optionId }: PermissionAnswer,
): Promise<void> {
  try {
    if (optionId === undefined) await effects.cancel(target)
    else await effects.answer(target, optionId)
  } catch (error) {
    if (error instanceof ControlFailedError && error.outcome === "settled") return
    throw error
  }
}

async function giveQuestionAnswer(
  effects: ConversationEffects,
  { target, choices }: Extract<Control, { kind: "answerQuestion" }>,
): Promise<boolean> {
  try {
    await effects.answerQuestion(target, choices)
    return true
  } catch (error) {
    if (error instanceof ControlFailedError && error.outcome === "settled") return false
    throw error
  }
}

async function turnedDown(
  effects: ConversationEffects,
  answer: PermissionAnswer,
): Promise<void> {
  try {
    await givePermissionAnswer(effects, answer)
  } catch (error) {
    if (error instanceof ControlFailedError && error.outcome === "applied") return
    throw error
  }
}

const reviewsOf = (answers: readonly PermissionAnswer[], serverId: string) =>
  answers.every(({ target }) => permissionTargetConversation(target) === serverId)

const detail = (error: unknown) =>
  error instanceof Error ? error.message : "The gateway request failed."
const refusalDetail = (error: unknown) =>
  (error instanceof SubmissionRefusedError
    ? submissionRefusalMessage(error.reason)
    : undefined) ?? detail(error)
const controlDetail = (error: unknown) =>
  (error instanceof ControlFailedError
    ? controlFailureMessage(error.reason, error.outcome)
    : undefined) ?? detail(error)

function sendOutcome(error: unknown, admissionAttempted: boolean): SendOutcome {
  if (error instanceof SubmissionRefusedError)
    return { kind: "refused", reupload: refusalReleasesImages(error.reason) }
  if (!admissionAttempted || isNotAdmitted(error))
    return { kind: "refused", reupload: false }
  return { kind: "uncertain" }
}

const commandFailure = (error: unknown): CommandFailure | undefined =>
  error instanceof SubmissionRefusedError || error instanceof ControlFailedError
    ? error.reason
    : undefined

function bindServerConversation(
  tabs: LocalTabs,
  id: string,
  serverId: string,
): LocalTabs {
  const current = tabs.conversations.find((item) => item.id === id)
  if (!current || current.serverConversationId) return tabs
  return {
    ...tabs,
    conversations: tabs.conversations.map((item) =>
      item.id === id ? { ...item, serverConversationId: serverId } : item,
    ),
  }
}

async function stopAfterAdmission(
  operation: PreparedOperation,
  id: string,
  { dispatch, extra }: Pick<GetThunkAPI<ThunkConfig>, "dispatch" | "extra">,
) {
  if (!operation.stopRequested) return
  try {
    await extra.conversation.stop(operation.prepared.target)
  } catch (error) {
    dispatch(
      showError({ id, message: controlDetail(error), failure: commandFailure(error) }),
    )
  }
}

const diagnosed = (error: unknown): SubmissionDiagnostic => ({
  message: detail(error),
  code: error instanceof SubmissionRefusedError ? error.code : undefined,
  agent: error instanceof SubmissionRefusedError ? error.agent : undefined,
})

async function admit(
  operation: PreparedOperation,
  id: string,
  { dispatch, extra }: Pick<GetThunkAPI<ThunkConfig>, "dispatch" | "extra">,
) {
  const { prepared } = operation
  const executionId = prepared.turnId
  const receipt = await extra.conversation.submit(prepared)
  if (receipt.sessionId !== prepared.sessionId || receipt.turnId !== executionId)
    throw new Error("Gateway returned a different submission identity.")
  dispatch(submissionAccepted({ id, executionId }))
  await stopAfterAdmission(operation, id, { dispatch, extra })
  operation.inflight = false
  extra.preparedOperations.delete(id, executionId)
  await dispatch(refollowConversation(id))
}

const expecting = (model: TurnModel | undefined) =>
  model === undefined
    ? {}
    : {
        ifSelection: {
          agent: model.selection.agent,
          model: model.selection.modelId,
        },
      }

function prepareTurn(turn: UserTurn, sessionId: string, screen?: SessionScreen) {
  const { turnId, actionId } = turn
  if (!turnId || !actionId) return undefined
  return prepareSubmission({
    sessionId,
    turnId,
    requestId: actionId,
    mode: turn.mode ?? "queued",
    text: contentMessage(turn.content),
    attachments: storedImages(turn.content),
    files: messageFiles(turn.content),
    ...(turn.answersAsk === undefined ? {} : { ifAskId: turn.answersAsk }),
    ...(turn.press === undefined ? {} : { press: turn.press }),
    ...(screen === undefined ? {} : { screen }),
    ...expecting(turn.model),
  })
}

type ModelStop = {
  readonly message: string
  readonly failure?: CommandFailure
  readonly diagnostic: SubmissionDiagnostic
}

function explainModel(error: unknown, agent: string): ModelAnswer<ModelStop> {
  const failed = error instanceof ModelChangeFailedError ? error : undefined
  const uncertain = failed?.uncertain ?? true
  return {
    code: failed?.code,
    uncertain,
    failure: {
      message: uncertain
        ? MODEL_UNCONFIRMED
        : failed?.reason === "not-connected"
          ? "Not connected to the gateway. Your message was not sent."
          : modelRefusalText(failed?.code, agentChoice(agent)?.name ?? agent),
      failure: failed?.reason,
      diagnostic: { message: detail(error), code: failed?.code, agent },
    },
  }
}

class ModelStopped extends Error {
  constructor(readonly stop: ModelStop) {
    super(stop.message)
    this.name = "ModelStopped"
  }
}

const stoppedBecause = (failure: CommandFailure | undefined, message: string) => ({
  message: (failure && submissionRefusalMessage(failure)) ?? message,
  failure,
  diagnostic: { message },
})

async function changeModelFirst(
  id: string,
  turn: UserTurn & { model: TurnModel },
  {
    dispatch,
    getState,
    extra,
  }: Pick<GetThunkAPI<ThunkConfig>, "dispatch" | "getState" | "extra">,
): Promise<"ready" | "waits" | "gone" | ModelStop> {
  const chat = () => getState().conversation.conversations.find((item) => item.id === id)
  const before = chat()
  const serverId = before?.serverConversationId
  const held = () => {
    const now = chat()
    return (
      now !== undefined &&
      now.serverConversationId === serverId &&
      waitingTogether(now)[0]?.turnId === turn.turnId
    )
  }
  if (!before || !serverId || !held()) return "gone"
  const { selection, isPick } = turn.model
  const plan = planModelChange(
    {
      wanted: selection,
      intent: isPick ? "pick" : undefined,
      attempt: undefined,
      current: before.remote && runsOn(before),
      unread: before.readError !== undefined,
      unknown:
        before.modelAsked?.state === "unknown" ? before.modelAsked.request : undefined,
      changing: false,
    },
    () => crypto.randomUUID(),
  )
  if (plan.step === "stop")
    return plan.why === "selection-changed"
      ? stoppedBecause("selection-changed", "The model changed in another window.")
      : stoppedBecause(
          undefined,
          "This conversation could not be refreshed, so your message was not sent.",
        )
  if (plan.step === "send") {
    if (plan.settlesPick) {
      dispatch(modelSettled({ id, selection, approvalMode: before.remote?.approvalMode }))
      dispatch(modelAsked({ id }))
    }
    return "ready"
  }
  const request = { selection, attempt: plan.attempt }
  dispatch(modelAsked({ id, asked: { request, state: "asking" } }))
  const result = await makeModelChange<ModelStop>(request, {
    held,
    ask: () => extra.conversation.changeModel(serverId, request),
    confirmed: ({ approvalMode }) =>
      void dispatch(modelSettled({ id, selection, approvalMode })),
    readAgain: async () => {
      await dispatch(refollowConversation(id))
      const unread = chat()?.readError
      if (unread) throw new ModelChangeFailedError(false, undefined, undefined, unread)
    },
    explain: (error) => explainModel(error, selection.agent),
  })
  switch (result.state) {
    case "confirmed":
      dispatch(modelAsked({ id }))
      return "ready"
    case "let-go":
      dispatch(modelAsked({ id }))
      return "gone"
    case "waiting":
      dispatch(modelAsked({ id, busyAt: before.revision }))
      await dispatch(refollowConversation(id))
      return "waits"
    case "refresh-required":
      dispatch(modelAsked({ id }))
      return stoppedBecause(
        undefined,
        "The model changed, but this conversation could not be refreshed. Your message was not sent.",
      )
    case "unknown":
      dispatch(modelAsked({ id, asked: { request, state: "unknown" } }))
      return result.failure
    case "refused":
      dispatch(modelRefused({ id, selection }))
      return result.failure
  }
}

export const sendWaiting = createAsyncThunk<
  void,
  Pick<SendDraftArg, "refused" | "screen" | "neverWaits"> & { id: string },
  ThunkConfig
>("conversation/sendWaiting", async ({ id, refused, screen, neverWaits }, api) => {
  const { dispatch, getState, extra } = api
  const conv = getState().conversation.conversations.find((item) => item.id === id)
  const serverId = conv?.serverConversationId
  if (!conv || !serverId || !waitingMessageDue(conv)) return
  const together = () =>
    getState().conversation.conversations.flatMap((item) =>
      item.id === id ? waitingTogether(item) : [],
    )
  const turn = together()[0]
  const model = turn?.model
  if (!turn?.turnId || !model) return
  const control = extra.controlTurns.take(id)
  if (!control) return
  const executionId = turn.turnId
  let operation: PreparedOperation | undefined
  let isOnModel = false
  let isBusy = false
  let admissionAttempted = false
  const fail = (turns: readonly UserTurn[], stop: ModelStop, outcome: SendOutcome) => {
    for (const { turnId } of turns)
      if (turnId)
        dispatch(submissionFailed({ id, executionId: turnId, outcome, ...stop }))
  }
  try {
    dispatch(controlStarted(id))
    const isMade = conv.serverReady === true
    const { agent, modelId } = model.selection
    const created = await extra.conversation.create(
      serverId,
      isMade ? conv.selection : { agent, model: modelId, approvalMode: "ask" },
    )
    if (created.sessionId !== serverId)
      throw new Error("Gateway returned a different conversation identity.")
    dispatch(conversationReady(id))
    if (isMade) {
      const change = await changeModelFirst(id, { ...turn, model }, api)
      if (change === "gone" || (change === "waits" && !neverWaits)) return
      isBusy = change === "waits"
      if (change !== "ready")
        throw new ModelStopped(
          change === "waits"
            ? stoppedBecause("turn-running", "The agent was still working.")
            : change,
        )
    } else {
      if (together()[0]?.turnId !== executionId) return
      dispatch(modelSettled({ id, selection: model.selection }))
    }
    isOnModel = true
    const prepared = prepareTurn(turn, serverId, screen)
    if (!prepared) return
    operation = { prepared, stopRequested: false, inflight: true }
    extra.preparedOperations.set(id, executionId, operation)
    dispatch(waitingSent({ id, executionId }))
    admissionAttempted = true
    await admit(operation, id, api)
  } catch (error) {
    const outcome = sendOutcome(error, admissionAttempted)
    if (operation) operation.inflight = false
    if (outcome.kind !== "uncertain") {
      extra.preparedOperations.delete(id, executionId)
      refused?.()
    }
    fail(
      isOnModel || isBusy ? [turn] : together(),
      error instanceof ModelStopped
        ? error.stop
        : {
            message: refusalDetail(error),
            failure: commandFailure(error),
            diagnostic: diagnosed(error),
          },
      outcome,
    )
    throw error
  } finally {
    const now = getState().conversation.conversations.find((item) => item.id === id)
    if (now && now.readRequest === undefined) await dispatch(refollowConversation(id))
    if (control.end()) dispatch(controlFinished(id))
  }
})

export const sendDraft = createAsyncThunk<void, SendDraftArg, ThunkConfig>(
  "conversation/sendDraft",
  async (input, { dispatch, getState, extra, rejectWithValue }) => {
    const tabs = getState().conversation
    const id = input.id ?? tabs.activeId
    const conv = tabs.conversations.find((item) => item.id === id)
    if (!conv) return rejectWithValue({ kind: "no-such-conversation" })
    const decline = declineReason(conv, input, extra.canChoosePaths)
    if (decline) {
      if (decline.askAgain) void dispatch(refollowConversation(id))
      if (decline.message) dispatch(showError({ id, message: decline.message }))
      return rejectWithValue({ kind: decline.kind })
    }
    const content = draftMessage(conv, input.content, input.besideDraft)
    const text = contentMessage(content)
    const images = storedImages(content)
    const files = messageFiles(content)
    const serverId = conv.serverConversationId ?? crypto.randomUUID()
    const effect = sendEffect(conv.remote, input)
    const targets = permissionTargets({
      sessionId: serverId,
      permissions: effect.turnDown.map(({ ask }) => ({ ...ask })),
    })
    const turnDown = effect.turnDown.flatMap(({ optionId }, index) => {
      const target = targets[index]
      return target ? [{ target, optionId }] : []
    })
    const executionId = input.executionId ?? crypto.randomUUID()
    const actionId = crypto.randomUUID()
    const model = modelForSend(conv, input)
    let prepared: PreparedSubmission
    try {
      prepared = prepareSubmission({
        sessionId: serverId,
        turnId: executionId,
        requestId: actionId,
        mode: effect.steering && !model ? "steering" : "queued",
        text,
        attachments: images,
        files,
        ...(input.answersAsk === undefined ? {} : { ifAskId: input.answersAsk }),
        ...(input.press === undefined ? {} : { press: input.press }),
        ...(input.screen === undefined || effect.steering
          ? {}
          : { screen: input.screen }),
        ...expecting(model),
      })
    } catch (error) {
      dispatch(showError({ id, message: detail(error) }))
      return rejectWithValue({ kind: "invalid-submission" })
    }
    if (model) {
      dispatch(
        submissionStarted({
          content,
          conversationId: id,
          prepared,
          model,
          retryTurnId: input.retryTurnId,
          besideDraft: input.besideDraft,
        }),
      )
      const { refused, screen, neverWaits } = input
      await dispatch(sendWaiting({ id, refused, screen, neverWaits })).unwrap()
      return
    }
    const operation: PreparedOperation = {
      prepared,
      stopRequested: false,
      inflight: true,
    }
    const operations = extra.preparedOperations
    operations.set(id, executionId, operation)
    dispatch(
      submissionStarted({
        content,
        conversationId: id,
        prepared,
        retryTurnId: input.retryTurnId,
        besideDraft: input.besideDraft,
        asked: input.asked,
      }),
    )
    let admissionAttempted = false
    let turn: ControlTurn | undefined
    try {
      extra.controlTurns.stop(id)
      if (turnDown.length > 0 || extra.controlTurns.busy(id)) {
        turn = await extra.controlTurns.takeNext(id)
        dispatch(controlStarted(id))
      }
      const created = await extra.conversation.create(serverId, conv.selection)
      if (created.sessionId !== serverId)
        throw new Error("Gateway returned a different conversation identity.")
      dispatch(conversationReady(id))
      for (const answer of turnDown) await turnedDown(extra.conversation, answer)
      admissionAttempted = true
      await admit(operation, id, { dispatch, extra })
    } catch (error) {
      operation.inflight = false
      const outcome = sendOutcome(error, admissionAttempted)
      if (outcome.kind !== "uncertain") {
        operations.delete(id, executionId)
        input.refused?.()
      }
      dispatch(
        submissionFailed({
          id,
          executionId,
          message:
            input.press !== undefined && error instanceof SubmissionRefusedError
              ? pressRefusalMessage(error.reason)
              : refusalDetail(error),
          outcome,
          failure: commandFailure(error),
          diagnostic: diagnosed(error),
        }),
      )
      if (turnDown.length > 0) await dispatch(refollowConversation(id))
      if (commandFailure(error) === "question-changed")
        return rejectWithValue({ kind: "question-changed" })
      throw error
    } finally {
      if (turn?.end()) dispatch(controlFinished(id))
    }
  },
)

export const workToHold =
  (edits: HeldEdits) =>
  (
    _: unknown,
    getState: () => ThunkConfig["state"],
    extra: ThunkConfig["extra"],
  ): HeldWork =>
    heldWork(
      getState().conversation,
      edits,
      (id, turnId) => extra.preparedOperations.get(id, turnId)?.stopRequested ?? false,
    )

export const takeBackWork = createAsyncThunk<void, HeldWork, ThunkConfig>(
  "conversation/takeBackWork",
  (held, { dispatch, getState, extra }) => {
    dispatch(workHandedBack(held))
    const stopped = stoppedTurns(held)
    for (const chat of getState().conversation.conversations)
      for (const turn of chat.turns) {
        const { serverConversationId: sessionId } = chat
        if (turn.from !== "user" || turn.receipt !== "unknown") continue
        if (!sessionId || !turn.turnId || !turn.actionId) continue
        if (extra.preparedOperations.get(chat.id, turn.turnId)) continue
        const prepared = prepareTurn(turn, sessionId)
        if (!prepared) continue
        extra.preparedOperations.set(chat.id, turn.turnId, {
          prepared,
          stopRequested: stopped.has(turn.turnId),
          inflight: false,
        })
      }
  },
)

export const sendAside =
  (input: {
    id: string
    content: MessageContent
    connected: boolean
    selection?: ConversationSelection
  }) =>
  (
    dispatch: (action: ReturnType<typeof showError | typeof draftMovedAside>) => unknown,
    getState: () => ThunkConfig["state"],
    extra: ThunkConfig["extra"],
  ): boolean => {
    const { id, content, connected, selection } = input
    const from = getState().conversation.conversations.find((item) => item.id === id)
    if (!from) return false
    const decline = declineAside(from, { content, connected }, extra.canChoosePaths)
    if (decline) {
      if (decline.message) dispatch(showError({ id, message: decline.message }))
      return false
    }
    dispatch(draftMovedAside({ id, content, selection }))
    return true
  }

export const sayBesideDraft =
  (input: {
    id: string
    content: MessageContent
    connected: boolean
    steering?: boolean
    asked?: AskedDecision
  }) =>
  (
    dispatch: ThunkDispatch<ThunkConfig["state"], ThunkConfig["extra"], UnknownAction>,
    getState: () => ThunkConfig["state"],
    extra: ThunkConfig["extra"],
  ): boolean => {
    const said = { ...input, besideDraft: true }
    const conv = getState().conversation.conversations.find(({ id }) => id === input.id)
    if (!conv) return false
    const isTaken = declineReason(conv, said, extra.canChoosePaths) === null
    void dispatch(sendDraft(said))
    return isTaken
  }

export const sendReadyAside = createAsyncThunk<
  void,
  { id: string; connected: boolean },
  ThunkConfig
>("conversation/sendReadyAside", async ({ id, connected }, { dispatch, getState }) => {
  const held = getState().conversation.conversations.find((item) => item.id === id)
  if (!held || !readyToSendAside(held)) return
  dispatch(asideTaken(id))
  await dispatch(sendDraft({ id, content: held.draft, connected }))
})

export const retryFailedTurn = createAsyncThunk<
  void,
  { id: string; turnId: string },
  ThunkConfig
>("conversation/retryFailedTurn", async ({ id, turnId }, { dispatch, getState }) => {
  dispatch(failedTurnRestored({ id, turnId }))
  const conv = getState().conversation.conversations.find((item) => item.id === id)
  if (!conv || conv.draft.length === 0 || !canSendAgain(conv, turnId)) return
  const refused = conv.turns.find((turn) => turn.id === turnId)
  await dispatch(
    sendDraft({
      id,
      content: conv.draft,
      retryTurnId: turnId,
      answersAsk: refused?.from === "user" ? refused.answersAsk : undefined,
      asked: refused?.from === "user" ? refused.sentWhileAsked : undefined,
    }),
  )
})

export const takeUploadStep =
  (change: UploadChange) =>
  (
    dispatch: (action: ReturnType<typeof uploadChanged>) => unknown,
    getState: () => ThunkConfig["state"],
  ): boolean => {
    const before = getState().conversation
    dispatch(uploadChanged(change))
    return getState().conversation !== before
  }

export const stageAttachment = createAsyncThunk<
  void,
  { id: string; placementId: string; file: UploadedFile; bytes: Blob },
  ThunkConfig
>(
  "conversation/stageAttachment",
  async (input, { dispatch, getState, extra, signal }) => {
    const target = { conversationId: input.id, placementId: input.placementId }
    const current = getState().conversation.conversations.find(
      (item) => item.id === target.conversationId,
    )
    if (
      !current?.draft.some(
        (part) => part.type === "file" && part.placementId === target.placementId,
      )
    )
      return
    const serverId = current.serverConversationId ?? crypto.randomUUID()
    dispatch(bindConversation({ id: target.conversationId, serverId }))
    try {
      const created = await extra.conversation.create(serverId, current.selection)
      if (created.sessionId !== serverId)
        throw new Error("Gateway returned a different conversation identity.")
      dispatch(conversationReady(target.conversationId))
      const image = await extra.conversation.stageAttachment(
        serverId,
        input.file,
        input.bytes,
        signal,
      )
      dispatch(
        uploadChanged({
          ...target,
          to: "stored",
          image,
        }),
      )
    } catch (error) {
      const reason: UploadFailure =
        error instanceof AttachmentStagingError
          ? error.reason
          : error instanceof SubmissionRefusedError &&
              error.reason === "conversation-deleted"
            ? "conversation-deleted"
            : "unavailable"
      dispatch(
        uploadChanged({
          ...target,
          to: "failed",
          reason,
        }),
      )
    }
  },
)

export const closeTab = createAsyncThunk<void, string, ThunkConfig>(
  "conversation/closeTab",
  async (id, { dispatch, getState, extra }) => {
    const current = getState().conversation.conversations.find((item) => item.id === id)
    dispatch(closeConversation(id))
    const remote = current?.remote
    if (
      !current?.serverConversationId ||
      !conversationHistoryEmpty(current) ||
      !remote ||
      remote.running ||
      remote.pending.length > 0
    )
      return
    try {
      await extra.conversation.close(current.serverConversationId)
    } catch (error) {
      console.warn("[nessa] an emptied conversation was not closed on the gateway", error)
    }
  },
)

type HeldFollow = { stop: () => void; once: boolean }
const followTables = new WeakMap<ThunkConfig["extra"], Map<string, HeldFollow>>()
function followsOf(extra: ThunkConfig["extra"]): Map<string, HeldFollow> {
  let table = followTables.get(extra)
  if (!table) followTables.set(extra, (table = new Map()))
  return table
}

type FollowApi = Pick<
  GetThunkAPI<ThunkConfig>,
  "dispatch" | "getState" | "extra" | "requestId"
>

function deepEqual(left: unknown, right: unknown): boolean {
  if (Object.is(left, right)) return true
  if (
    left === null ||
    right === null ||
    typeof left !== "object" ||
    typeof right !== "object"
  )
    return false
  if (Array.isArray(left) || Array.isArray(right)) {
    if (!Array.isArray(left) || !Array.isArray(right) || left.length !== right.length)
      return false
    for (let i = 0; i < left.length; i++) {
      if (!deepEqual(left[i], right[i])) return false
    }
    return true
  }
  const a = left as Record<string, unknown>
  const b = right as Record<string, unknown>
  for (const key of Object.keys(a)) {
    const value = a[key]
    if (value === undefined) continue
    if (!Object.hasOwn(b, key) || !deepEqual(value, b[key])) return false
  }
  for (const key of Object.keys(b)) {
    if (b[key] === undefined) continue
    if (!Object.hasOwn(a, key) || a[key] === undefined) return false
  }
  return true
}

export function viewsEqual(left: ConversationView, right: ConversationView): boolean {
  if (left === right) return true
  if (
    left.revision !== right.revision ||
    left.messages.length !== right.messages.length ||
    left.sessionId !== right.sessionId ||
    left.lifecycle.phase !== right.lifecycle.phase ||
    left.tools.length !== right.tools.length ||
    left.pending.length !== right.pending.length ||
    left.permissions.length !== right.permissions.length ||
    left.questions.length !== right.questions.length ||
    left.reviewsWaiting.length !== right.reviewsWaiting.length ||
    left.questionsWaiting.length !== right.questionsWaiting.length ||
    left.artifacts.length !== right.artifacts.length ||
    left.notes.length !== right.notes.length ||
    left.unreadable.length !== right.unreadable.length ||
    left.approvalModes.length !== right.approvalModes.length ||
    left.title !== right.title ||
    left.approvalMode !== right.approvalMode ||
    left.usageLimitAutoContinue !== right.usageLimitAutoContinue ||
    left.queueComplete !== right.queueComplete ||
    left.transcriptState !== right.transcriptState ||
    left.truncated !== right.truncated ||
    left.unreadableTruncated !== right.unreadableTruncated ||
    left.interactionViewError !== right.interactionViewError
  )
    return false
  if (left.messages.length > 0) {
    const lastLeft = left.messages[left.messages.length - 1]
    const lastRight = right.messages[right.messages.length - 1]
    if (
      !lastLeft ||
      !lastRight ||
      lastLeft.turnId !== lastRight.turnId ||
      lastLeft.status !== lastRight.status ||
      lastLeft.error !== lastRight.error ||
      lastLeft.parts.length !== lastRight.parts.length
    )
      return false
    if (lastLeft.parts.length > 0) {
      const lastPartLeft = lastLeft.parts[lastLeft.parts.length - 1]
      const lastPartRight = lastRight.parts[lastRight.parts.length - 1]
      if (
        !lastPartLeft ||
        !lastPartRight ||
        lastPartLeft.offset !== lastPartRight.offset ||
        lastPartLeft.kind !== lastPartRight.kind ||
        lastPartLeft.text !== lastPartRight.text
      )
        return false
    }
  }
  return deepEqual(left, right)
}

async function followTab(id: string, once: boolean, api: FollowApi): Promise<void> {
  const { dispatch, getState, extra, requestId } = api
  const current = getState().conversation.conversations.find((item) => item.id === id)
  if (!current?.serverConversationId) return
  const serverId = current.serverConversationId
  const follows = followsOf(extra)
  follows.get(id)?.stop()
  dispatch(readStarted({ id, requestId }))
  await new Promise<void>((settled) => {
    let stopping = () => {}
    let applied: ConversationView | undefined
    const told = () => {
      settled()
      if (once) stopping()
    }
    const stop = extra.conversation.follow(serverId, {
      view: (view) => {
        if (view.sessionId !== serverId) {
          console.warn(
            "[nessa] a conversation was not refreshed",
            "unavailable",
            new Error("Gateway returned a different conversation identity."),
          )
          dispatch(readFailed({ id, requestId, reason: "unavailable" }))
          applied = undefined
        } else {
          if (!applied || !viewsEqual(applied, view))
            dispatch(viewReceived({ id, requestId, serverId, view }))
          applied = view
        }
        told()
      },
      failed: (reason, cause) => {
        console.warn("[nessa] a conversation was not refreshed", reason, cause)
        dispatch(readFailed({ id, requestId, reason }))
        applied = undefined
        told()
      },
    })
    let stopped = false
    stopping = () => {
      if (stopped) return
      stopped = true
      stop()
      if (follows.get(id)?.stop === stopping) follows.delete(id)
      settled()
    }
    follows.set(id, { stop: stopping, once })
  })
}

export const followConversation = createAsyncThunk<void, string, ThunkConfig>(
  "conversation/follow",
  (id, api) => followTab(id, false, api),
)

export const refollowConversation = createAsyncThunk<void, string, ThunkConfig>(
  "conversation/refollow",
  (id, api) => followTab(id, followsOf(api.extra).get(id)?.once ?? true, api),
)

export const unfollowConversation = createAsyncThunk<void, string, ThunkConfig>(
  "conversation/unfollow",
  async (id, { dispatch, extra }) => {
    followsOf(extra).get(id)?.stop()
    dispatch(invalidateRead(id))
  },
)

export type Control =
  | { kind: "setApprovalMode"; mode: ApprovalMode; by?: "pick" | "held" }
  | { kind: "close" }
  | { kind: "reorder"; executionIds: string[] }
  | { kind: "remove"; target: ExecutionTarget }
  | { kind: "answer"; answers: readonly PermissionAnswer[] }
  | {
      kind: "answerQuestion"
      target: QuestionTarget
      choices: readonly QuestionChoice[] | null
    }
  | { kind: "stop"; target: ExecutionTarget }
  | { kind: "retry"; target: ExecutionTarget }
function captureControl(source: Control): Control {
  const command = { ...source }
  if (command.kind === "reorder") {
    const executionIds: string[] = []
    for (let index = 0; index < command.executionIds.length; index++)
      executionIds.push(command.executionIds[index])
    command.executionIds = executionIds
  }
  if (command.kind === "answer")
    command.answers = command.answers.map((answer) => Object.freeze({ ...answer }))
  if (command.kind === "answerQuestion")
    command.choices = captureQuestionChoices(command.choices)
  return Object.freeze(command)
}

export const setUsageLimitAutoContinue = createAsyncThunk<void, boolean, ThunkConfig>(
  "conversation/setUsageLimitAutoContinue",
  async (enabled, { extra }) => {
    await extra.conversation.setUsageLimitAutoContinue(enabled)
  },
)

export const controlConversation = createAsyncThunk<
  void,
  { id: string; control: Control },
  ThunkConfig
>(
  "conversation/control",
  async ({ id, control: source }, { dispatch, getState, extra }) => {
    const control = captureControl(source)
    const current = getState().conversation.conversations.find((item) => item.id === id)
    if (!current?.serverConversationId) return
    const serverId = current.serverConversationId
    if (control.kind === "answer" && !reviewsOf(control.answers, serverId)) return
    if (
      control.kind === "answerQuestion" &&
      questionTargetConversation(control.target) !== serverId
    )
      return
    if (
      (control.kind === "stop" ||
        control.kind === "remove" ||
        control.kind === "retry") &&
      executionTargetConversation(control.target) !== serverId
    )
      return
    if (control.kind === "stop") {
      const operation = extra.preparedOperations.get(id, control.target.turnId)
      if (operation) operation.stopRequested = true
      try {
        await extra.conversation.stop(control.target)
      } catch (error) {
        dispatch(
          showError({
            id,
            message: controlDetail(error),
            failure: commandFailure(error),
          }),
        )
        throw error
      } finally {
        await dispatch(refollowConversation(id))
      }
      return
    }
    if (current.controlPending) return
    const retryOperation =
      control.kind === "retry"
        ? extra.preparedOperations.get(id, control.target.turnId)
        : undefined
    if (
      control.kind === "retry" &&
      (!retryOperation ||
        !current.turns.some(
          (turn) =>
            turn.from === "user" &&
            turn.turnId === control.target.turnId &&
            turn.receipt === "unknown",
        ))
    )
      return
    const requestedOrder = control.kind === "reorder" ? control.executionIds : []
    const turn = extra.controlTurns.take(id)
    if (!turn) return
    if (retryOperation) retryOperation.inflight = true
    const workedWhenAsked = keepsWorking(current)
    const ranAt = current.remote?.approvalMode
    try {
      dispatch(
        control.kind === "setApprovalMode" && control.by === "held"
          ? heldAccessStarted(id)
          : controlStarted(id),
      )
      if (control.kind === "close")
        dispatch(cancellationChanged({ id, status: "cancelling" }))
      const created = await extra.conversation.create(serverId, current.selection)
      if (created.sessionId !== serverId)
        throw new Error("Gateway returned a different conversation identity.")
      dispatch(conversationReady(id))
      switch (control.kind) {
        case "setApprovalMode":
          await extra.conversation.setApprovalMode(serverId, control.mode)
          dispatch(accessHeld({ id }))
          break
        case "close":
          await extra.conversation.close(serverId)
          dispatch(cancellationChanged({ id, status: "cancelled" }))
          dispatch(uploadsReleased(id))
          break
        case "reorder": {
          const result = await extra.conversation.reorder(serverId, requestedOrder)
          if (result === "queue_changed")
            dispatch(
              showError({
                id,
                message:
                  "The queue changed before the move. Its current order has been refreshed.",
              }),
            )
          if (result === "priority_conflict")
            dispatch(
              showError({
                id,
                message: "Steering messages must stay ahead of ordinary queued messages.",
              }),
            )
          break
        }
        case "remove":
          await extra.conversation.remove(control.target)
          break
        case "answer":
          for (const answer of control.answers) {
            if (turn.stopped()) break
            await givePermissionAnswer(extra.conversation, answer)
          }
          break
        case "answerQuestion":
          if (!(await giveQuestionAnswer(extra.conversation, control))) {
            const words = (control.choices ?? []).flatMap(
              ({ ownWords }) => ownWords ?? [],
            )
            if (words.length > 0) dispatch(wordsKept({ id, words: words.join("\n\n") }))
          }
          break
        case "retry": {
          const executionId = control.target.turnId
          const operation = retryOperation
          if (!operation) throw new Error("Retry intent was not captured.")
          dispatch(submissionReattempted({ id, executionId }))
          const receipt = await extra.conversation.submit(operation.prepared)
          if (
            receipt.sessionId !== operation.prepared.sessionId ||
            receipt.turnId !== executionId
          )
            throw new Error("Gateway returned a different submission identity.")
          dispatch(submissionAccepted({ id, executionId }))
          await stopAfterAdmission(operation, id, { dispatch, extra })
          break
        }
      }
      await dispatch(refollowConversation(id))
    } catch (error) {
      if (control.kind === "close") {
        dispatch(cancellationChanged({ id }))
        dispatch(uploadsReleased(id))
      }
      await dispatch(refollowConversation(id))
      if (control.kind === "setApprovalMode" && control.by && ranAt) {
        const now = getState().conversation.conversations.find((item) => item.id === id)
        const pick = { mode: control.mode, from: ranAt }
        const refused = refusedPick(pick, {
          failure: commandFailure(error),
          atWork: workedWhenAsked || (now !== undefined && keepsWorking(now)),
          runsAt: now?.remote?.approvalMode ?? ranAt,
        })
        dispatch(accessHeld({ id, held: refused === "held" ? pick : undefined }))
        if (refused !== "said") return
      }
      dispatch(
        control.kind === "retry" && commandFailure(error) === "question-changed"
          ? submissionFailed({
              id,
              executionId: control.target.turnId,
              message: refusalDetail(error),
              outcome: sendOutcome(error, true),
              failure: "question-changed",
            })
          : showError({
              id,
              message: controlDetail(error),
              failure: commandFailure(error),
            }),
      )
      throw error
    } finally {
      if (retryOperation) {
        retryOperation.inflight = false
        extra.preparedOperations.prune(getState().conversation.conversations)
      }
      if (turn.end()) dispatch(controlFinished(id))
    }
  },
)
export const pickAccess = createAsyncThunk<
  void,
  { id: string; mode: ApprovalMode },
  ThunkConfig
>("conversation/pickAccess", async ({ id, mode }, { dispatch, getState }) => {
  const current = getState().conversation.conversations.find((item) => item.id === id)
  if (!current || !takesAccessPick(current)) return
  if (current.remote?.approvalMode === mode) {
    dispatch(accessHeld({ id }))
    return
  }
  await dispatch(
    controlConversation({ id, control: { kind: "setApprovalMode", mode, by: "pick" } }),
  )
})

export const applyHeldAccess = createAsyncThunk<void, string, ThunkConfig>(
  "conversation/applyHeldAccess",
  async (id, { dispatch, getState }) => {
    const current = getState().conversation.conversations.find((item) => item.id === id)
    if (!current?.accessHeld || !heldAccessDue(current)) return
    const { mode } = current.accessHeld
    await dispatch(
      controlConversation({ id, control: { kind: "setApprovalMode", mode, by: "held" } }),
    )
  },
)

export const raiseAccess = createAsyncThunk<
  "taken" | "changing" | "refused",
  { id: string; mode: ApprovalMode },
  ThunkConfig
>("conversation/raiseAccess", async ({ id, mode }, { dispatch, getState }) => {
  const current = getState().conversation.conversations.find((item) => item.id === id)
  if (!current?.serverConversationId) return "refused"
  if (current.controlPending) return "changing"
  const finished = await dispatch(
    controlConversation({ id, control: { kind: "setApprovalMode", mode } }),
  )
  return controlConversation.rejected.match(finished) ? "refused" : "taken"
})

function capturedTurn(turns: readonly Turn[]): string | undefined {
  const running = [...turns]
    .reverse()
    .find((turn) => turn.from === "assistant" && turn.status === "running" && turn.turnId)
  if (running?.turnId) return running.turnId
  for (const turn of [...turns].reverse()) {
    if (turn.from !== "user" || !turn.turnId) continue
    if (
      turn.receipt === "sending" ||
      turn.receipt === "accepted" ||
      turn.receipt === "queued" ||
      turn.receipt === "unknown"
    )
      return turn.turnId
  }
  return undefined
}
export const stopGenerating = createAsyncThunk<
  void,
  { conversationId?: string } | undefined,
  ThunkConfig
>("conversation/stop", async (input, { dispatch, getState, extra }) => {
  const id = input?.conversationId ?? getState().conversation.activeId
  const current = getState().conversation.conversations.find((item) => item.id === id)
  const executionId = current ? capturedTurn(current.turns) : undefined
  if (!executionId) return
  const operation = extra.preparedOperations.get(id, executionId)
  const target =
    operation?.prepared.target ??
    (current?.serverConversationId
      ? executionTargets({
          sessionId: current.serverConversationId,
          messages: current.turns.flatMap((turn) =>
            turn.turnId ? [{ turnId: turn.turnId }] : [],
          ),
          pending: current.remote?.pending ?? [],
        }).find((target) => target.turnId === executionId)
      : undefined)
  if (!target) return
  await dispatch(controlConversation({ id, control: { kind: "stop", target } })).unwrap()
})

const conversationSlice = createSlice({
  name: "conversation",
  initialState: emptyLocalTabs(),
  reducers: {
    restoreConversations(state, action: PayloadAction<SavedConversationTabs>) {
      return restoreConversationTabs(state, action.payload)
    },
    workHandedBack(state, action: PayloadAction<HeldWork>) {
      return restoreHeldWork(state, action.payload)
    },
    cancellationChanged(
      state,
      action: PayloadAction<{ id: string; status?: "cancelling" | "cancelled" }>,
    ) {
      const current = state.conversations.find((item) => item.id === action.payload.id)
      if (current) current.cancellationStatus = action.payload.status
    },
    renameConversation(state, action: PayloadAction<{ id: string; title: string }>) {
      const current = state.conversations.find((item) => item.id === action.payload.id)
      const title = action.payload.title.trim().slice(0, 120)
      if (current && title) {
        current.title = title
        current.titleEdited = true
      }
    },
    attachFiles(
      state,
      action: PayloadAction<{ files: AttachmentResource[]; conversationId: string }>,
    ) {
      return gateway.attachFiles(
        state,
        action.payload.files,
        action.payload.conversationId,
      )
    },
    removeFile(state, action: PayloadAction<string>) {
      return gateway.removeFile(state, action.payload)
    },
    uploadChanged(state, action: PayloadAction<UploadChange>) {
      return gateway.changeUpload(state, action.payload)
    },
    uploadsReleased(state, action: PayloadAction<string>) {
      return gateway.forgetStoredUploads(state, action.payload)
    },
    moveActive(state, action: PayloadAction<-1 | 1>) {
      return gateway.moveActive(state, action.payload)
    },
    setActive(state, action: PayloadAction<string>) {
      return gateway.setActive(state, action.payload)
    },
    setDraft(state, action: PayloadAction<{ draft: MessageContent; id?: string }>) {
      return gateway.setDraft(state, action.payload)
    },
    wordsKept(state, action: PayloadAction<{ id: string; words: string }>) {
      return addWordsToDraft(state, action.payload)
    },
    setSelection(
      state,
      action: PayloadAction<{ id: string; selection: ConversationSelection }>,
    ) {
      const current = state.conversations.find((item) => item.id === action.payload.id)
      if (current && conversationSelectionOpen(current)) {
        current.selection = action.payload.selection
      }
    },
    openConversation(state) {
      return gateway.openConversation(state)
    },
    draftMovedAside(
      state,
      action: PayloadAction<{
        id: string
        content: MessageContent
        selection?: ConversationSelection
      }>,
    ) {
      return moveDraftAside(state, action.payload)
    },
    quoteCommented(
      state,
      action: PayloadAction<{ id: string; quoteId: string; comment: string }>,
    ) {
      return commentOnQuote(state, action.payload)
    },
    quoteRemoved(state, action: PayloadAction<{ id: string; quoteId: string }>) {
      return removeQuote(state, action.payload)
    },
    asideTaken(state, action: PayloadAction<string>) {
      return takeAside(state, action.payload)
    },
    chooseModel(state, action: PayloadAction<ConversationSelection>) {
      return gateway.chooseModel(state, action.payload)
    },
    openListed(
      state,
      action: PayloadAction<{ serverConversationId: string; title: string | null }>,
    ) {
      return gateway.openListed(state, action.payload)
    },
    openAsked(
      state,
      action: PayloadAction<{ serverConversationId: string; title: string | null }>,
    ) {
      return gateway.openListed(state, action.payload, { activate: false })
    },
    closeConversation(state, action: PayloadAction<string>) {
      return gateway.closeConversation(state, action.payload)
    },
    bindConversation(state, action: PayloadAction<{ id: string; serverId: string }>) {
      return bindServerConversation(state, action.payload.id, action.payload.serverId)
    },
    conversationReady(state, action: PayloadAction<string>) {
      const current = state.conversations.find((item) => item.id === action.payload)
      if (current) current.serverReady = true
    },
    submissionStarted(
      state,
      action: PayloadAction<{
        content: MessageContent
        conversationId: string
        prepared: PreparedSubmission
        model?: TurnModel
        retryTurnId?: string
        besideDraft?: boolean
        asked?: AskedDecision
      }>,
    ) {
      const { content, conversationId } = action.payload
      const prepared = preparedSubmissionFields(action.payload.prepared)
      return beginSend(
        bindServerConversation(state, conversationId, prepared.sessionId),
        {
          content,
          conversationId,
          executionId: prepared.turnId,
          actionId: prepared.requestId,
          mode: prepared.mode,
          answersAsk: prepared.ifAskId,
          asked: action.payload.asked,
          press: prepared.press,
          model: action.payload.model,
          retryTurnId: action.payload.retryTurnId,
          besideDraft: action.payload.besideDraft,
        },
      )
    },
    waitingSent(state, { payload }: PayloadAction<{ id: string; executionId: string }>) {
      return sendWaitingTurn(state, payload.id, payload.executionId)
    },
    waitingTakenBack(state, { payload }: PayloadAction<{ id: string; turnId: string }>) {
      return takeBackWaiting(state, payload.id, payload.turnId)
    },
    modelAsked(
      state,
      { payload }: PayloadAction<{ id: string; asked?: ModelAsked; busyAt?: string }>,
    ) {
      const current = state.conversations.find((item) => item.id === payload.id)
      if (!current) return
      current.modelAsked = payload.asked
      current.modelBusyAt = payload.busyAt
    },
    modelSettled(
      state,
      {
        payload: { id, ...confirmed },
      }: PayloadAction<{
        id: string
        selection: ModelSelection
        approvalMode?: ApprovalMode
      }>,
    ) {
      return settleModel(state, id, confirmed)
    },
    modelRefused(
      state,
      { payload }: PayloadAction<{ id: string; selection: ModelSelection }>,
    ) {
      const current = state.conversations.find((item) => item.id === payload.id)
      if (!current) return
      current.modelAsked = undefined
      if (current.stagedModel && sameSelection(current.stagedModel, payload.selection))
        current.stagedModel = undefined
    },
    submissionReattempted(
      state,
      action: PayloadAction<{ id: string; executionId: string }>,
    ) {
      return reattemptSend(state, action.payload.id, action.payload.executionId)
    },
    submissionAccepted(
      state,
      action: PayloadAction<{ id: string; executionId: string }>,
    ) {
      const current = state.conversations.find((item) => item.id === action.payload.id)
      const turn = current?.turns.find(
        (turn) => turn.from === "user" && turn.turnId === action.payload.executionId,
      )
      if (turn?.from === "user" && turn.receipt !== "delivered") {
        turn.receipt = "accepted"
        turn.error = undefined
      }
      if (current) current.readRequest = undefined
    },
    failedTurnDiscarded(
      state,
      { payload }: PayloadAction<{ id: string; turnId: string; withDraft?: boolean }>,
    ) {
      return discardFailedTurn(state, payload.id, payload.turnId, payload.withDraft)
    },
    failedTurnRestored(state, action: PayloadAction<{ id: string; turnId: string }>) {
      return restoreFailedTurn(state, action.payload.id, action.payload.turnId)
    },
    submissionFailed(
      state,
      action: PayloadAction<{
        id: string
        executionId: string
        message: string
        outcome: SendOutcome
        diagnostic?: SubmissionDiagnostic
        failure?: CommandFailure
      }>,
    ) {
      return failSend(
        state,
        action.payload.id,
        action.payload.executionId,
        action.payload.message,
        action.payload.outcome,
        action.payload.failure,
        action.payload.diagnostic,
      )
    },
    showError(
      state,
      action: PayloadAction<{ id: string; message: string; failure?: CommandFailure }>,
    ) {
      const current = state.conversations.find((item) => item.id === action.payload.id)
      if (current) {
        current.error = action.payload.message
        current.failure = action.payload.failure
        current.errorTurn = undefined
      }
    },
    readStarted(state, action: PayloadAction<{ id: string; requestId: string }>) {
      const current = state.conversations.find((item) => item.id === action.payload.id)
      if (current) current.readRequest = action.payload.requestId
    },
    invalidateRead(state, action: PayloadAction<string>) {
      const current = state.conversations.find((item) => item.id === action.payload)
      if (current) current.readRequest = undefined
    },
    readFailed(
      state,
      action: PayloadAction<{ id: string; requestId: string; reason: ReadFailure }>,
    ) {
      const current = state.conversations.find((item) => item.id === action.payload.id)
      if (current?.readRequest === action.payload.requestId)
        current.readError = action.payload.reason
    },
    viewReceived(
      state,
      action: PayloadAction<{
        id: string
        requestId: string
        serverId: string
        view: ConversationView
      }>,
    ) {
      const { id, requestId, serverId, view } = action.payload
      const index = state.conversations.findIndex((item) => item.id === id)
      const current = state.conversations[index]
      if (
        current?.readRequest === requestId &&
        current.serverConversationId === serverId
      ) {
        state.conversations[index] = {
          ...applyView(current, view),
          readRequest: requestId,
        } as Draft<Conversation>
      }
    },
    controlStarted(state, action: PayloadAction<string>) {
      const current = state.conversations.find((item) => item.id === action.payload)
      if (current) {
        current.controlPending = true
        current.readRequest = undefined
        current.error = undefined
        current.failure = undefined
        current.errorTurn = undefined
      }
    },
    heldAccessStarted(state, action: PayloadAction<string>) {
      const current = state.conversations.find((item) => item.id === action.payload)
      if (!current) return
      current.controlPending = true
      current.readRequest = undefined
    },
    accessHeld(state, action: PayloadAction<{ id: string; held?: HeldAccess }>) {
      const current = state.conversations.find((item) => item.id === action.payload.id)
      if (current) current.accessHeld = action.payload.held
    },
    controlFinished(state, action: PayloadAction<string>) {
      const current = state.conversations.find((item) => item.id === action.payload)
      if (current) current.controlPending = false
    },
  },
  extraReducers: (builder) => {
    builder.addCase(conversationDeleted, (state, action) =>
      forgetDeleted(state, action.payload),
    )
  },
})
export const {
  restoreConversations,
  workHandedBack,
  cancellationChanged,
  renameConversation,
  attachFiles,
  removeFile,
  uploadChanged,
  uploadsReleased,
  setActive,
  moveActive,
  setDraft,
  wordsKept,
  setSelection,
  openConversation,
  draftMovedAside,
  asideTaken,
  quoteCommented,
  quoteRemoved,
  chooseModel,
  openListed,
  openAsked,
  closeConversation,
  bindConversation,
  conversationReady,
  submissionStarted,
  submissionAccepted,
  submissionReattempted,
  waitingSent,
  waitingTakenBack,
  modelAsked,
  modelSettled,
  modelRefused,
  submissionFailed,
  failedTurnDiscarded,
  failedTurnRestored,
  showError,
  readStarted,
  invalidateRead,
  readFailed,
  viewReceived,
  controlStarted,
  controlFinished,
  heldAccessStarted,
  accessHeld,
} = conversationSlice.actions
export const conversationReducer: typeof conversationSlice.reducer = (state, action) => {
  const next = conversationSlice.reducer(state, action)
  return next.conversations === state?.conversations
    ? next
    : boundSentPreviews(next, MAX_SENT_PREVIEW_BYTES)
}
export { conversationHistoryReducer } from "./history"

export { attachmentResourceUsage } from "../../application/queries/attachment-resources"
export { canSendAgain } from "../../application/usecases/send-draft"

export { AttachmentResource } from "../../model"
