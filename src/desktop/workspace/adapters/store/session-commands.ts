import type { TimerPress } from "../../../../conversation"
import type { Companion, CompanionToRemove } from "../../model/companion"
import { addListener, type UnknownAction } from "@reduxjs/toolkit"
import type { DesktopStore } from "../../../store"
import type { SignInAgent } from "../../../../provider-authentication/model/recovery"
import {
  acceptSelection,
  applyStagedModel,
  modelChanging,
  retryModelRefresh,
  selectionForMessage,
} from "./model-commands"
import {
  atWork,
  messageText,
  refusedOpening,
  type TurnMessage,
  type QuestionChoice,
} from "../../model/transcript"
import { differentFlight } from "../../application/question-flights"
import {
  failureReason,
  WorkspaceSourceError,
  type ApprovalScope,
  type Initiator,
  type WorkspaceDependencies,
} from "../../application/ports"
import type { WorkspaceFailureReason } from "../../model/failure"
import type { ChatAct } from "../../model/chat-act"
import { mayChangeModel } from "../../../../chat-core"
import type { ModelRef } from "../../model/workspace-index"
import type { TranscriptQuestion } from "../../model/transcript"
import type { ArtifactAsk } from "../../model/artifacts"
import type { ViewPress } from "../../../../conversation"
import {
  draftImagesRefusal,
  draftKind,
  type DraftImage,
  type DraftImageRefusal,
  isFileLost,
} from "../../model/draft-images"
import {
  QUOTED_SELECTION_LIMITS,
  quotedMessageText,
  quotedPassageOf,
  type QuotedPassage,
  type QuotedSelectionRefusal,
} from "../../../../conversation"
import { composerQuoteRefusal } from "../../application/usecases/sessions"
import {
  messageTextFits,
  uploadedFileName,
  uploadMediaType,
} from "@nessa/client/internal"
import { handoverOf, takesMessages } from "../../model/handover"
import { knownToSource } from "../../model/revision"
import {
  answerOf,
  answering,
  channelOf,
  draftOf,
  entry,
  holdsOutboxEntry,
  isChatHeld,
  modelForNextTurn,
  viewSelection,
  onScreen,
  sessionOf,
  sideChatOf,
  startsIn,
  type ComposerDraft,
  type ComposerSelection,
  type WorkspaceState,
} from "../../application/workspace-state"
import { accessToStart } from "../../application/usecases/access"
import { baseChoiceOf } from "../../application/usecases/chat-base"
import {
  baseDiagnostic,
  baseOf,
  branchesUnread,
  refusesBase,
} from "../../model/chat-base"
import type { AccessMode } from "../../model/access"
import { usualPlaceFound } from "./base-commands"
import type { WorkspaceCommand } from "./commands"
import {
  profileBindingAnswered,
  readChatProfiles,
  profileToBindNow,
  profileTurnNow,
  chatProfilesSettled,
  teamChat,
} from "./profile-commands"
import { DRAFT_IMAGE_LIMITS } from "./draft-image-limits"
import { workspaceActions } from "./slice"

const {
  accessCaptured,
  accessChoiceDropped,
  approvalAnswering,
  approvalFailed,
  composerImagesAdded,
  composerQuoteAdded,
  messageDelivered,
  messageResent,
  messageSent,
  baseAsked,
  baseRefused,
  baseUnsure,
  sendFailed,
} = workspaceActions

function hasCurrentHome(state: WorkspaceState, sessionId: string): boolean {
  const draft = draftOf(state, sessionId)
  const session = sessionOf(state, sessionId)
  const local = draft ?? (session && !knownToSource(session) ? session : undefined)
  return !local || Boolean(channelOf(state, local.channelId))
}

export function sendWaits(state: WorkspaceState, sessionId: string): boolean {
  const model = modelForNextTurn(state, sessionId)
  if (isChatHeld(state, sessionId)) return true
  if (!model || !hasCurrentHome(state, sessionId) || modelChanging(state, sessionId))
    return true
  const session = sessionOf(state, sessionId)
  return (
    session !== undefined &&
    knownToSource(session) &&
    !teamChat(state, sessionId) &&
    selectionForMessage(state, sessionId, model) === undefined
  )
}

function deliver(
  sessionId: string,
  message: TurnMessage,
  model: ModelRef,
  initiator: Initiator,
): WorkspaceCommand<Promise<SendOutcome>> {
  return async (dispatch, getState, { workspace, newId }) => {
    const asked = sessionOf(getState().workspace, sessionId)
    if (asked && !knownToSource(asked)) await dispatch(chatProfilesSettled(sessionId))
    const isPlaced = await dispatch(usualPlaceFound(sessionId))
    const state = getState().workspace
    const session = sessionOf(state, sessionId)
    const stillHeld = () => holdsOutboxEntry(getState().workspace, sessionId, message)
    if (!session || !holdsOutboxEntry(state, sessionId, message)) return "not-asked"
    if (dispatch(refuseStaleAnswer(sessionId, message))) return "stale"
    if (!isPlaced) {
      dispatch(
        sendFailed({
          sessionId,
          messageId: message.id,
          reason: "unavailable",
          model,
          diagnostic: branchesUnread,
        }),
      )
      return "refused"
    }
    const profile = profileTurnNow(state, sessionId)
    const profileStart = knownToSource(session) ? undefined : profile
    const runsOn = profile?.model ?? model
    const selection = profile?.selection ?? message.selection
    if (!knownToSource(session) && teamChat(state, sessionId) && !profileStart) {
      dispatch(
        sendFailed({
          sessionId,
          messageId: message.id,
          reason: "not-supported",
          model,
          diagnostic: { code: "profile_required", message: "Choose a profile." },
        }),
      )
      return "not-asked"
    }
    if (!hasCurrentHome(state, sessionId)) {
      dispatch(
        sendFailed({
          sessionId,
          messageId: message.id,
          reason: "unavailable",
          model: runsOn,
          diagnostic: { message: "This project is no longer available." },
        }),
      )
      return "not-asked"
    }
    const binding = profileToBindNow(state, sessionId)
    const profileIfUnbound = binding?.requestId === undefined
    const profileRequestId = binding
      ? (binding.requestId ?? message.defaultProfileRequestId ?? newId())
      : undefined
    const starting = knownToSource(session)
      ? undefined
      : profileStart
        ? { mode: profileStart.access, by: "profile" as const }
        : accessToStart(state, sessionId)
    if (starting?.by === "person")
      dispatch(accessCaptured({ sessionId, mode: starting.mode }))
    if (starting?.by === "profile") dispatch(accessChoiceDropped({ sessionId }))
    if (!stillHeld()) return "not-asked"
    const isStart = !knownToSource(session)
    if (isStart) dispatch(baseAsked({ sessionId }))
    const base = baseOf(baseChoiceOf(getState().workspace, sessionId))
    const ask = (access: AccessMode | undefined) =>
      workspace.send({
        sessionId,
        initiator,
        messageId: message.id,
        text: messageText(message),
        ...(message.expectedAskId === undefined
          ? {}
          : { expectedAskId: message.expectedAskId }),
        ...(message.returnsAsk ? { returnsAsk: true as const } : {}),
        ...(message.followUpOf === undefined ? {} : { followUpOf: message.followUpOf }),
        ...(message.voiceGrantId === undefined
          ? {}
          : { voiceGrantId: message.voiceGrantId }),
        ...(message.localImages?.length ? { images: message.localImages } : {}),
        ...(message.spoken ? { spoken: true as const } : {}),
        ...(message.artifact ? { artifact: message.artifact } : {}),
        ...(message.press ? { press: message.press } : {}),
        model: runsOn,
        ...(selection ? { selection } : {}),
        ...(message.queued ? { queued: true } : {}),
        ...(binding && profileRequestId !== undefined
          ? {
              profileId: binding.profileId,
              profileIfUnbound,
              profileRequestId,
              onProfileBindingResult: () => {
                if (!teamChat(getState().workspace, sessionId)) return
                dispatch(
                  profileBindingAnswered({ sessionId, requestId: profileRequestId }),
                )
                void dispatch(readChatProfiles(sessionId, true))
              },
            }
          : {}),
        start: knownToSource(session)
          ? undefined
          : {
              channelId: startsIn(state, session.channelId, sessionId),
              title: session.title,
              ...(access ? { access } : {}),
              ...(base ? { base } : {}),
            },
      })
    try {
      try {
        await ask(starting?.mode)
      } catch (error) {
        if (
          starting?.by !== "window" ||
          !(error instanceof WorkspaceSourceError) ||
          error.diagnostic?.code !== "approval_mode_unavailable"
        )
          throw error
        if (!stillHeld()) return "not-asked"
        await ask(undefined)
      }
      dispatch(messageDelivered({ sessionId, messageId: message.id }))
      return "sent"
    } catch (error) {
      const reason = failureReason(error)
      const uncertain =
        message.expectedAskId !== undefined && error instanceof WorkspaceSourceError
          ? error.uncertain
          : undefined
      const outcome = messageOutcome(reason, uncertain)
      if (isStart)
        dispatch(
          error instanceof WorkspaceSourceError && refusesBase(error.diagnostic?.code)
            ? baseRefused({ sessionId, messageId: message.id })
            : baseUnsure({ sessionId }),
        )
      if (stillHeld())
        dispatch(
          sendFailed({
            sessionId,
            messageId: message.id,
            reason,
            model: runsOn,
            ...(message.expectedAskId !== undefined && outcome === "unknown"
              ? { failureAt: "answer-unconfirmed" as const }
              : {}),
            diagnostic:
              error instanceof WorkspaceSourceError
                ? baseDiagnostic(base, error.diagnostic)
                : {
                    message:
                      error instanceof Error
                        ? error.message
                        : "The gateway request failed.",
                  },
          }),
        )
      return outcome
    }
  }
}

export type SendOutcome =
  "sent" | "refused" | "unknown" | "not-asked" | "waiting" | "stale" | "too-long"

export function messageTooLong(
  text: string,
  images: readonly DraftImage[] = [],
  quote?: string,
): boolean {
  const files = images.filter(({ kind }) => kind === "file")
  const carried = files.flatMap(({ name, mimeType }) => [name, mimeType])
  return !messageTextFits(text, quote === undefined ? carried : [...carried, quote])
}

function messageOutcome(reason: WorkspaceFailureReason, uncertain?: boolean) {
  if (!uncertain && reason === "not-waiting") return "stale"
  return outcomeOf(reason, uncertain)
}

export function refuseStaleAnswer(
  sessionId: string,
  message: TurnMessage,
): WorkspaceCommand<boolean> {
  return (dispatch, getState) => {
    if (
      message.expectedAskId === undefined ||
      sessionOf(getState().workspace, sessionId)?.ask?.askId === message.expectedAskId
    )
      return false
    dispatch(
      sendFailed({
        sessionId,
        messageId: message.id,
        reason: "not-waiting",
        diagnostic: {
          code: "stale_permission",
          message: "This question is no longer waiting.",
        },
      }),
    )
    return true
  }
}

export function sendMessage({
  sessionId,
  text,
  initiator,
  messageId,
  expectedAskId,
  returnsAsk,
  followUpOf,
  voiceGrantId,
  spoken = false,
  selection,
  artifact: named,
  press,
}: {
  sessionId: string
  artifact?: ArtifactAsk
  press?: ViewPress
  messageId?: string
  expectedAskId?: string
  returnsAsk?: true
  followUpOf?: string
  voiceGrantId?: string
} & (
  | { initiator: Initiator; text: string; spoken?: boolean; selection?: never }
  | { initiator: "person"; selection: ComposerSelection; text?: never; spoken?: never }
)): WorkspaceCommand<Promise<SendOutcome>> {
  return async (dispatch, getState, { now, newId }) => {
    const quoted = selection?.quoteIds
      ? (entry(getState().workspace.composerQuotes, sessionId) ?? [])
      : []
    const content = selection
      ? quotedMessageText(quoted, selection.draft?.text ?? "")
      : (text ?? "").trim()
    if (!content && !selection?.imageIds?.length) return "not-asked"
    const about = named ?? entry(getState().workspace.drafts, sessionId)?.about
    const attached = selection?.imageIds?.length
      ? entry(getState().workspace.composerImages, sessionId)
      : undefined
    if (messageTooLong(content, attached, about?.quote)) return "too-long"
    if (
      selection?.imageIds?.length &&
      isFileLost(entry(getState().workspace.composerImages, sessionId))
    )
      return "not-asked"
    const before = getState().workspace
    if (entry(before.modelChoices, sessionId)?.state === "refresh-required") {
      const pick = entry(before.stagedModels, sessionId)
      if (!(await dispatch(retryModelRefresh(sessionId)))) return "not-asked"
      if (entry(getState().workspace.stagedModels, sessionId) !== pick) return "not-asked"
    }
    const state = getState().workspace
    const model = modelForNextTurn(state, sessionId)
    if (!model || sendWaits(state, sessionId)) return "not-asked"
    const team = teamChat(state, sessionId)
    const session = sessionOf(state, sessionId)
    const artifact = named ?? entry(state.drafts, sessionId)?.about
    const target =
      team && session && knownToSource(session)
        ? profileTurnNow(state, sessionId)?.selection
        : selectionForMessage(state, sessionId, model)
    const previous = entry(state.outbox, sessionId)
    const takesPick =
      entry(state.stagedModels, sessionId) === model &&
      !previous?.some(
        (row) => row.delivery?.state === "waiting" && row.delivery.model === model,
      )
    const message: TurnMessage = {
      ...(expectedAskId === undefined ? {} : { expectedAskId }),
      ...(returnsAsk ? { returnsAsk: true as const } : {}),
      ...(followUpOf === undefined ? {} : { followUpOf }),
      ...(voiceGrantId === undefined ? {} : { voiceGrantId }),
      ...(target ? { selection: target } : {}),
      ...(target && !team ? { selectionIntent: takesPick ? "pick" : "guard" } : {}),
      id:
        messageId ??
        (selection ? entry(state.composerMessages, sessionId)?.id : undefined) ??
        newId(),
      role: "user",
      at: now(),
      parts: [{ kind: "text", text: content }],
      ...(spoken ? { spoken: true as const } : {}),
      ...(artifact && !press ? { artifact } : {}),
      ...(press ? { press } : {}),
      ...(team ? { defaultProfileRequestId: newId() } : {}),
      delivery: { state: "sending", model },
    }
    dispatch(messageSent({ sessionId, message, initiator, selection }))
    const admitted = entry(getState().workspace.outbox, sessionId)?.find(
      (row) => row.id === message.id && !previous?.includes(row),
    )
    if (!admitted) return "not-asked"
    return dispatch(deliverOnStagedModel(sessionId, admitted, model, initiator))
  }
}

export function startChatOutOfSight({
  channelId,
  text,
}: {
  channelId: string
  text: string
}): WorkspaceCommand<string | null> {
  return (dispatch, getState, { newId }) => {
    const before = getState().workspace.drafts
    dispatch(workspaceActions.draftOutOfSight({ draftId: newId(), channelId }))
    const { drafts } = getState().workspace
    const sessionId = Object.keys(drafts).find((id) => !Object.hasOwn(before, id))
    if (sessionId === undefined) return null
    void dispatch(sendMessage({ sessionId, text, initiator: "person" }))
    if (sessionOf(getState().workspace, sessionId)) return sessionId
    dispatch(workspaceActions.draftLetGo({ draftId: sessionId }))
    return null
  }
}

export function sendOrKeep(sessionId: string, text: string): WorkspaceCommand {
  return (dispatch) =>
    void dispatch(sendMessage({ sessionId, text, initiator: "person" })).then(
      (outcome) => {
        if (outcome === "not-asked" || outcome === "too-long")
          dispatch(workspaceActions.setComposerText({ sessionId, text }))
      },
    )
}

export type ComposerElementAdded =
  | { readonly added: true; readonly quoteId: string }
  | { readonly added: false; readonly refusal: QuotedSelectionRefusal | "gone" }

export function addComposerImages({
  sessionId,
  files,
}: {
  sessionId: string
  files: readonly File[]
}): WorkspaceCommand<DraftImageRefusal | null> {
  return (dispatch, getState, { newId }) => {
    if (files.length === 0) return null
    const offered = files.map((file) => {
      const mimeType = uploadMediaType(file.type)
      return { file, mimeType, kind: draftKind(mimeType, DRAFT_IMAGE_LIMITS) }
    })
    const held = entry(getState().workspace.composerImages, sessionId) ?? []
    const refusal = draftImagesRefusal(
      held,
      offered.map(({ file, kind, mimeType }) => ({ size: file.size, kind, mimeType })),
      DRAFT_IMAGE_LIMITS,
    )
    if (refusal) return refusal
    const images: DraftImage[] = offered.map(({ file, mimeType, kind }) => ({
      id: newId(),
      kind,
      name: uploadedFileName(file.name, kind === "image" ? "Pasted image" : "File"),
      mimeType,
      size: file.size,
      url: URL.createObjectURL(file),
    }))
    dispatch(composerImagesAdded({ sessionId, images }))
    const kept = new Set(
      (entry(getState().workspace.composerImages, sessionId) ?? []).map(
        (image) => image.url,
      ),
    )
    for (const image of images) if (!kept.has(image.url)) URL.revokeObjectURL(image.url)
    return null
  }
}

export const removeComposerImage = workspaceActions.composerImageRemoved

export function addComposerQuote({
  sessionId,
  quote,
  comment,
}: {
  sessionId: string
  quote: string
  comment: string
}): WorkspaceCommand<QuotedSelectionRefusal | null> {
  return (dispatch, getState, { newId }) => {
    const passage = quotedPassageOf(quote, comment)
    const refusal = composerQuoteRefusal(getState().workspace, sessionId, passage)
    if (refusal || !passage) return refusal ?? "empty"
    dispatch(composerQuoteAdded({ sessionId, quote: { id: newId(), ...passage } }))
    return null
  }
}

export function addComposerElement({
  sessionId,
  passage: given,
  picture,
}: {
  sessionId: string
  passage: QuotedPassage
  picture: File | null
}): WorkspaceCommand<ComposerElementAdded> {
  return (dispatch, getState, { newId }) => {
    const passage = quotedPassageOf(
      given.quote,
      given.comment,
      QUOTED_SELECTION_LIMITS,
      given.kind,
    )
    const refusal = composerQuoteRefusal(getState().workspace, sessionId, passage)
    if (refusal || !passage) return { added: false, refusal: refusal ?? "empty" }
    const pictured =
      picture !== null &&
      dispatch(addComposerImages({ sessionId, files: [picture] })) === null
    const pictureId = pictured
      ? entry(getState().workspace.composerImages, sessionId)?.at(-1)?.id
      : undefined
    const quote = {
      id: newId(),
      ...passage,
      ...(pictureId === undefined ? {} : { pictureId }),
    }
    dispatch(composerQuoteAdded({ sessionId, quote }))
    const held = entry(getState().workspace.composerQuotes, sessionId)
    return held?.some(({ id }) => id === quote.id)
      ? { added: true, quoteId: quote.id }
      : { added: false, refusal: "gone" }
  }
}

export const editComposerQuote = workspaceActions.composerQuoteEdited
export const removeComposerQuote = workspaceActions.composerQuoteRemoved

export type AnswerDelivery = Exclude<SendOutcome, "waiting"> | "awaiting-transcript"

const listen = addListener.withTypes<{ workspace: WorkspaceState }>()

function transcriptFrom(action: UnknownAction) {
  if (workspaceActions.transcriptLoaded.match(action)) return action.payload.transcript
  if (
    workspaceActions.updateReceived.match(action) &&
    action.payload.update.kind === "transcript"
  )
    return action.payload.update.transcript
}

function failedAnswer(message: TurnMessage | undefined) {
  const delivery = message?.delivery
  if (delivery?.state === "failed")
    return delivery.answerUnconfirmed
      ? "awaiting-transcript"
      : messageOutcome(delivery.reason, false)
}

function transcriptConfirms(action: UnknownAction, sessionId: string, messageId: string) {
  const transcript = transcriptFrom(action)
  return (
    transcript?.sessionId === sessionId &&
    transcript.messages.some((message) => message.id === messageId)
  )
}

export function watchUnconfirmedAnswers(
  store: DesktopStore,
  retired: (
    sessionId: string,
    askId: string,
    messageId: string,
    delivered: boolean,
  ) => void,
) {
  return store.dispatch(
    listen({
      predicate: (_, current, previous) =>
        current.workspace.outbox !== previous.workspace.outbox,
      effect: (action, api) => {
        const before = api.getOriginalState().workspace.outbox
        const after = api.getState().workspace.outbox
        for (const [sessionId, rows] of Object.entries(before)) {
          const remaining = entry(after, sessionId)
          if (rows === remaining) continue
          for (const row of rows) {
            if (
              row.expectedAskId === undefined ||
              row.delivery?.state !== "failed" ||
              !row.delivery.answerUnconfirmed ||
              remaining?.some((message) => message.id === row.id)
            )
              continue
            retired(
              sessionId,
              row.expectedAskId,
              row.id,
              transcriptConfirms(action, sessionId, row.id),
            )
          }
        }
      },
    }),
  )
}

export function observeAnswerDelivery(
  store: DesktopStore,
  sessionId: string,
  messageId: string,
  command: WorkspaceCommand<Promise<SendOutcome>>,
  ended: AbortSignal,
): Promise<AnswerDelivery | undefined> {
  const row = (state: WorkspaceState) =>
    entry(state.outbox, sessionId)?.find((message) => message.id === messageId)
  return new Promise((resolve) => {
    if (ended.aborted) return resolve(undefined)
    let settled = false
    const finish = (result?: AnswerDelivery) => {
      if (settled) return
      settled = true
      stop()
      ended.removeEventListener("abort", cancel)
      resolve(result)
    }
    const cancel = () => finish()
    const stop = store.dispatch(
      listen({
        predicate: (_, current, previous) =>
          current.workspace.outbox !== previous.workspace.outbox,
        effect: (action, api) => {
          const before = row(api.getOriginalState().workspace)
          const after = row(api.getState().workspace)
          if (after === before) return
          if (!after) {
            if (transcriptConfirms(action, sessionId, messageId)) finish("sent")
            else finish(before?.delivery?.state === "sending" ? "unknown" : "not-asked")
            return
          }
          if (!after.delivery) return finish("sent")
          if (after.delivery !== before?.delivery && after.delivery.state === "failed")
            finish(failedAnswer(after))
        },
      }),
    )
    ended.addEventListener("abort", cancel, { once: true })
    void store.dispatch(command).then(
      (result) => {
        if (settled || result === "waiting") return
        finish(failedAnswer(row(store.getState().workspace)) ?? result)
      },
      (error: unknown) => {
        if (settled) return
        console.error("Sending a decision answer failed", error)
        finish("unknown")
      },
    )
  })
}

function queuedEntry(state: WorkspaceState, sessionId: string) {
  return entry(state.outbox, sessionId)?.find(
    (row) =>
      row.delivery?.state === "waiting" ||
      (row.queued &&
        (row.delivery?.state === "sending" ||
          (row.delivery?.state === "failed" && row.delivery.selectionApplied))),
  )
}

function turnBusy(state: WorkspaceState, sessionId: string) {
  const transcript = entry(state.transcripts, sessionId)
  return transcript ? atWork(transcript) : sessionOf(state, sessionId)?.status !== "idle"
}

export function sendWaitingMessage(sessionId: string): WorkspaceCommand {
  return (dispatch, getState) => {
    const state = getState().workspace
    const next = queuedEntry(state, sessionId)
    if (
      next?.delivery?.state !== "waiting" ||
      dispatch(refuseStaleAnswer(sessionId, next))
    )
      return
    if (
      isChatHeld(state, sessionId) ||
      turnBusy(state, sessionId) ||
      modelChanging(state, sessionId) ||
      entry(state.accessChoices, sessionId)?.state === "changing"
    )
      return
    const { initiator, model, afterRevision } = next.delivery
    if (
      afterRevision !== undefined &&
      (entry(state.transcripts, sessionId)?.revision ?? 0) <= afterRevision
    )
      return
    dispatch(messageResent({ sessionId, messageId: next.id }))
    const admitted = entry(getState().workspace.outbox, sessionId)?.find(
      (row) => row.id === next.id && row.delivery?.state === "sending",
    )
    if (admitted)
      void dispatch(deliverOnStagedModel(sessionId, admitted, model, initiator))
  }
}

function deliverOnStagedModel(
  sessionId: string,
  message: TurnMessage,
  model: ModelRef,
  initiator: Initiator,
): WorkspaceCommand<Promise<SendOutcome>> {
  return async (dispatch, getState) => {
    if (
      entry(getState().workspace.modelChoices, sessionId)?.state === "refresh-required" &&
      !(await dispatch(retryModelRefresh(sessionId, message)))
    ) {
      if (!holdsOutboxEntry(getState().workspace, sessionId, message)) return "not-asked"
      dispatch(
        sendFailed({ sessionId, messageId: message.id, model, reason: "unavailable" }),
      )
      return "unknown"
    }
    const state = getState().workspace
    if (!holdsOutboxEntry(state, sessionId, message)) return "not-asked"
    if (dispatch(refuseStaleAnswer(sessionId, message))) return "stale"
    if (teamChat(state, sessionId))
      return dispatch(deliver(sessionId, message, model, initiator))
    const ahead = queuedEntry(state, sessionId)
    const choice = entry(state.modelChoices, sessionId)
    const changing =
      message.selection &&
      mayChangeModel({
        wanted: message.selection,
        attempt: message.attempt,
        current: viewSelection(state, sessionId),
        unknown: choice?.state === "unknown" ? choice : undefined,
      })
    if ((ahead && ahead !== message) || (changing && turnBusy(state, sessionId))) {
      dispatch(
        workspaceActions.messageWaiting({
          sessionId,
          messageId: message.id,
          delivery: { state: "waiting", model, initiator },
        }),
      )
      return "waiting"
    }
    const staged = await dispatch(applyStagedModel(sessionId, message, model, initiator))
    const held = entry(getState().workspace.outbox, sessionId)?.find(
      (row) =>
        row.id === message.id &&
        row.delivery?.state === "sending" &&
        (row === message || (message.selection && row.selection === message.selection)),
    )
    if (!held || !staged) return "not-asked"
    if (staged.state === "ready")
      return dispatch(deliver(sessionId, held, model, initiator))
    if (staged.state === "waiting") {
      dispatch(
        workspaceActions.messageWaiting({
          sessionId,
          messageId: message.id,
          delivery: {
            state: "waiting",
            model,
            initiator,
            afterRevision: staged.afterRevision,
          },
        }),
      )
      return "waiting"
    }
    dispatch(
      sendFailed({
        sessionId,
        messageId: message.id,
        reason: staged.reason,
        model,
        failureAt: staged.state,
        ...(staged.diagnostic ? { diagnostic: staged.diagnostic } : {}),
      }),
    )
    return outcomeOf(staged.reason)
  }
}

export function resendMessage({
  sessionId,
  messageId,
  initiator,
}: {
  sessionId: string
  messageId: string
  initiator: Initiator
}): WorkspaceCommand<Promise<SendOutcome>> {
  return async (dispatch, getState, { workspace }) => {
    const state = getState().workspace
    const refused = entry(state.outbox, sessionId)?.find(
      (message) => message.id === messageId,
    )
    if (refused?.delivery?.state !== "failed" || isChatHeld(state, sessionId))
      return "not-asked"
    if (refused.delivery.answerUnconfirmed) return "unknown"
    if (
      refused.delivery.reason === "not-waiting" ||
      dispatch(refuseStaleAnswer(sessionId, refused))
    )
      return "stale"
    const model = refused.selection
      ? refused.delivery.model
      : modelForNextTurn(state, sessionId)
    if (!model || !hasCurrentHome(state, sessionId) || modelChanging(state, sessionId))
      return "not-asked"
    if (entry(state.modelChoices, sessionId)?.state === "refresh-required") {
      if (!(await dispatch(retryModelRefresh(sessionId, refused)))) return "unknown"
      if (
        !holdsOutboxEntry(getState().workspace, sessionId, refused) ||
        modelChanging(getState().workspace, sessionId) ||
        isChatHeld(getState().workspace, sessionId)
      )
        return "not-asked"
    } else if (refused.delivery.diagnostic?.code === "selection_changed") {
      try {
        const transcript = await workspace.transcript(sessionId, "fresh")
        if (!holdsOutboxEntry(getState().workspace, sessionId, refused))
          return "not-asked"
        if (teamChat(getState().workspace, sessionId)) {
          dispatch(workspaceActions.transcriptLoaded({ transcript }))
          const refreshed = await dispatch(readChatProfiles(sessionId, true))
          if (!refreshed) return "unknown"
          if (!profileTurnNow(getState().workspace, sessionId)) return "not-asked"
        } else dispatch(acceptSelection(sessionId, transcript))
      } catch (error) {
        return outcomeOf(failureReason(error))
      }
      const current = getState().workspace
      if (
        !holdsOutboxEntry(current, sessionId, refused) ||
        modelChanging(current, sessionId) ||
        isChatHeld(current, sessionId)
      )
        return "not-asked"
    }
    dispatch(messageResent({ sessionId, messageId }))
    const admitted = entry(getState().workspace.outbox, sessionId)?.find(
      (row) => row.id === messageId && row.delivery?.state === "sending",
    )
    if (!admitted) return "not-asked"
    if (refused.delivery.selectionApplied)
      return dispatch(deliver(sessionId, admitted, model, initiator))
    return dispatch(deliverOnStagedModel(sessionId, admitted, model, initiator))
  }
}

export function retryOpening({
  sessionId,
  retry,
}: {
  sessionId: string
  retry: (messageId: string) => Promise<void>
}): WorkspaceCommand<Promise<"started" | "refused">> {
  return async (_, getState, { workspace }) => {
    const started = workspace.startFresh
      ? await workspace.startFresh(sessionId).catch(() => false)
      : false
    const refused =
      entry(getState().workspace.outbox, sessionId)?.filter((message) =>
        refusedOpening(message.delivery),
      ) ?? []
    for (const message of refused) await retry(message.id)
    return started ? "started" : "refused"
  }
}

export type AnswerOutcome = "sent" | "refused" | "unknown" | "answering" | "not-asked"

function outcomeOf(
  reason: WorkspaceFailureReason,
  uncertain: boolean = reason === "unavailable",
): "refused" | "unknown" {
  return uncertain ? "unknown" : "refused"
}

function answer(
  sessionId: string,
  approvalId: string,
  shownIn: ApprovalPlace,
  send: (dependencies: WorkspaceDependencies) => Promise<void>,
): WorkspaceCommand<Promise<AnswerOutcome>> {
  return async (dispatch, getState, dependencies) => {
    const state = getState().workspace
    const approval = entry(state.transcripts, sessionId)?.approvals.find(
      (asked) => asked.id === approvalId,
    )
    const seen =
      onScreen(state, sessionId) ||
      (shownIn === "browser-tab" && approval?.browser !== undefined)
    if (!seen || !approval) return "not-asked"
    if (answering(answerOf(state, sessionId, approvalId), approvalId)) return "answering"
    const token = dependencies.newId()
    dispatch(approvalAnswering({ sessionId, approvalId: approval.id, token }))
    try {
      await send(dependencies)
      return "sent"
    } catch (error) {
      const reason = failureReason(error)
      dispatch(approvalFailed({ sessionId, approvalId: approval.id, token, reason }))
      return outcomeOf(reason)
    }
  }
}

export type ApprovalPlace = "chat" | "browser-tab"

export function approve({
  sessionId,
  approvalId,
  scope = "once",
  initiator,
  optionId,
  shownIn = "chat",
}: {
  sessionId: string
  approvalId: string
  scope?: ApprovalScope
  initiator: Initiator
  optionId: string
  shownIn?: ApprovalPlace
}): WorkspaceCommand<Promise<AnswerOutcome>> {
  return answer(sessionId, approvalId, shownIn, ({ workspace }) =>
    workspace.approve(sessionId, approvalId, scope, initiator, optionId),
  )
}

export function retryReview({
  sessionId,
  approvalId,
}: {
  sessionId: string
  approvalId: string
}): WorkspaceCommand {
  return (_dispatch, _getState, { workspace }) =>
    workspace.retryReview?.(sessionId, approvalId)
}

export function loadEarlier({
  sessionId,
  wanted,
}: {
  sessionId: string
  wanted: readonly number[]
}): WorkspaceCommand<Promise<boolean>> {
  return async (_dispatch, _getState, { workspace }) =>
    (await workspace.loadEarlier?.(sessionId, wanted).catch((error: unknown) => {
      console.warn("Earlier turns were not read", error)
      return false
    })) ?? false
}

export type QuestionOutcome =
  | { readonly status: "sent" }
  | { readonly status: "not-asked" }
  | { readonly status: "different" }
  | { readonly status: "refused"; readonly reason: WorkspaceFailureReason }
  | { readonly status: "unknown"; readonly reason: WorkspaceFailureReason }

export function answerQuestion({
  sessionId,
  executionId,
  questionId,
  choices,
  initiator,
  key,
}: {
  sessionId: string
  executionId: string
  questionId: string
  choices: readonly QuestionChoice[] | null
  initiator: Initiator
  key?: string
}): WorkspaceCommand<Promise<QuestionOutcome>> {
  return async (_dispatch, getState, { workspace, questionFlights }) => {
    const state = getState().workspace
    const same = (question: TranscriptQuestion) =>
      question.executionId === executionId &&
      question.questionId === questionId &&
      question.key === key &&
      question.loading === undefined
    const shown =
      onScreen(state, sessionId) &&
      entry(state.transcripts, sessionId)?.questions?.some(same) === true
    const queued = sessionOf(state, sessionId)?.questions?.some(same) === true
    if (!shown && !queued) return { status: "not-asked" }
    const flight = JSON.stringify([sessionId, executionId, questionId, key])
    const stamp = JSON.stringify([choices, initiator])
    const outcome = await questionFlights.join(flight, stamp, async () => {
      try {
        await workspace.answerQuestion(
          sessionId,
          executionId,
          questionId,
          choices,
          initiator,
          key,
        )
        return { status: "sent" as const }
      } catch (error) {
        const reason = failureReason(error)
        return reason === "unavailable"
          ? { status: "unknown" as const, reason }
          : { status: "refused" as const, reason }
      }
    })
    if (outcome === differentFlight) return { status: "different" }
    return outcome
  }
}

export function deny({
  sessionId,
  approvalId,
  initiator,
  optionId,
  shownIn = "chat",
}: {
  sessionId: string
  approvalId: string
  initiator: Initiator
  optionId: string
  shownIn?: ApprovalPlace
}): WorkspaceCommand<Promise<AnswerOutcome>> {
  return answer(sessionId, approvalId, shownIn, ({ workspace }) =>
    workspace.deny(sessionId, approvalId, initiator, optionId),
  )
}

export type ChangeOutcome = "sent" | "refused" | "unknown" | "not-asked"

type ChatActed =
  | { readonly outcome: "sent" }
  | { readonly outcome: "refused" | "unknown"; readonly reason: WorkspaceFailureReason }

export type StopOutcome = ChangeOutcome | "nothing-running"

function changeChat(
  asked: {
    act: ChatAct
    sessionId: string
    initiator: Initiator
    saidBy?: "caller"
  },
  change: () => Promise<unknown>,
): WorkspaceCommand<Promise<ChatActed>> {
  return async (_dispatch, getState, { chatActs }) => {
    const { act, sessionId } = asked
    const isSaidHere = asked.initiator === "person" && asked.saidBy !== "caller"
    const title = sessionOf(getState().workspace, sessionId)?.title ?? ""
    if (isSaidHere) chatActs.asked(act, sessionId)
    try {
      await change()
      return { outcome: "sent" }
    } catch (error) {
      const reason = failureReason(error)
      const outcome = outcomeOf(
        reason,
        error instanceof WorkspaceSourceError ? error.uncertain : undefined,
      )
      console.warn("A chat action failed", act, sessionId, reason)
      const isOver =
        (act === "stop" && reason === "not-waiting") ||
        (act === "delete" && !sessionOf(getState().workspace, sessionId))
      if (isSaidHere && !isOver)
        chatActs.failed({ act, sessionId, title, outcome, reason })
      return { outcome, reason }
    }
  }
}

export function stopTurn({
  sessionId,
  initiator,
}: {
  sessionId: string
  initiator: Initiator
}): WorkspaceCommand<Promise<StopOutcome>> {
  return async (dispatch, getState, { workspace }) => {
    const state = getState().workspace
    const transcript = entry(state.transcripts, sessionId)
    const isAsked = onScreen(state, sessionId) || state.heldSession === sessionId
    if (!isAsked || !transcript) return "not-asked"
    if (!atWork(transcript)) return "nothing-running"
    const acted = await dispatch(
      changeChat({ act: "stop", sessionId, initiator }, () =>
        workspace.stop(sessionId, initiator),
      ),
    )
    return acted.outcome !== "sent" && acted.reason === "not-waiting"
      ? "nothing-running"
      : acted.outcome
  }
}

export function commentOn({
  sessionId,
  draft,
}: {
  sessionId: string
  draft: ComposerDraft | undefined
}): WorkspaceCommand<Promise<ChangeOutcome>> {
  return async (dispatch, _getState, { workspace }) => {
    const note = draft?.text.trim()
    if (!draft || !note || !workspace.comment) return "not-asked"
    try {
      await workspace.comment(sessionId, note)
      dispatch(
        workspaceActions.composerDraftKept({ sessionId, revision: draft.revision }),
      )
      return "sent"
    } catch (error) {
      const reason = failureReason(error)
      console.warn("Could not leave a note", sessionId, reason)
      return outcomeOf(reason)
    }
  }
}

export function pinSession({
  sessionId,
  pinned,
  initiator,
}: {
  sessionId: string
  pinned: boolean
  initiator: Initiator
}): WorkspaceCommand<Promise<ChangeOutcome>> {
  return async (dispatch, getState, { workspace }) => {
    const { setPinned } = workspace
    const session = sessionOf(getState().workspace, sessionId)
    if (!setPinned || !session || session.pinned === pinned || !knownToSource(session))
      return "not-asked"
    const { outcome } = await dispatch(
      changeChat({ act: "pin", sessionId, initiator }, () =>
        setPinned(sessionId, pinned, initiator),
      ),
    )
    return outcome
  }
}

export function putCompanion({
  sessionId,
  companion,
}: {
  sessionId: string
  companion: Companion
}): WorkspaceCommand<Promise<ChangeOutcome>> {
  return async (_dispatch, _getState, { workspace }) => {
    try {
      await workspace.setCompanion(sessionId, companion, "person")
      return "sent"
    } catch (error) {
      const reason = failureReason(error)
      console.warn("Could not put something beside a session", sessionId, reason)
      return outcomeOf(reason)
    }
  }
}

export function removeCompanion({
  sessionId,
  companion,
}: {
  sessionId: string
  companion: CompanionToRemove
}): WorkspaceCommand<Promise<ChangeOutcome>> {
  return async (_dispatch, _getState, { workspace }) => {
    try {
      await workspace.removeCompanion(sessionId, companion, "person")
      return "sent"
    } catch (error) {
      const reason = failureReason(error)
      console.warn("Could not remove what stands beside a session", sessionId, reason)
      return outcomeOf(reason)
    }
  }
}

export function pressTimer({
  sessionId,
  press,
}: {
  sessionId: string
  press: TimerPress
}): WorkspaceCommand<Promise<void>> {
  return async (_dispatch, _getState, { workspace }) =>
    workspace.pressTimer(sessionId, press, "person")
}

export function archiveSession({
  sessionId,
  initiator,
}: {
  sessionId: string
  initiator: Initiator
}): WorkspaceCommand<Promise<ChangeOutcome>> {
  return async (dispatch, getState, { workspace }) => {
    const session = sessionOf(getState().workspace, sessionId)
    if (!session || !knownToSource(session)) return "not-asked"
    const { outcome } = await dispatch(
      changeChat({ act: "archive", sessionId, initiator }, () =>
        workspace.archive(sessionId, initiator),
      ),
    )
    return outcome
  }
}

export function renameSession({
  sessionId,
  title,
  initiator,
}: {
  sessionId: string
  title: string
  initiator: Initiator
}): WorkspaceCommand<Promise<ChangeOutcome>> {
  return async (dispatch, getState, { workspace }) => {
    const session = sessionOf(getState().workspace, sessionId)
    if (!session || !knownToSource(session)) return "not-asked"
    const { outcome } = await dispatch(
      changeChat({ act: "rename", sessionId, initiator }, () =>
        workspace.rename(sessionId, title, initiator),
      ),
    )
    return outcome
  }
}

export function forkSession({
  sessionId,
  initiator,
}: {
  sessionId: string
  initiator: Initiator
}): WorkspaceCommand<Promise<ChangeOutcome>> {
  return async (dispatch, getState, { workspace }) => {
    const session = sessionOf(getState().workspace, sessionId)
    if (!session || !knownToSource(session)) return "not-asked"
    const { chats } = getState().workspace.handover
    if (!takesMessages(handoverOf(chats, sessionId))) return "not-asked"
    const { outcome } = await dispatch(
      changeChat({ act: "fork", sessionId, initiator }, async () => {
        const forked = await workspace.fork(sessionId, initiator)
        dispatch(workspaceActions.openSession({ sessionId: forked }))
      }),
    )
    return outcome
  }
}

export function startSideChat({
  sessionId,
  initiator,
}: {
  sessionId: string
  initiator: Initiator
}): WorkspaceCommand<Promise<string | undefined>> {
  return async (dispatch, getState, { workspace }) => {
    const session = sessionOf(getState().workspace, sessionId)
    if (!session || !knownToSource(session)) return undefined
    const { chats } = getState().workspace.handover
    if (!takesMessages(handoverOf(chats, sessionId))) return undefined
    dispatch(workspaceActions.openSession({ sessionId }))
    const open = sideChatOf(getState().workspace, sessionId)
    if (open) return open.id
    let side: string | undefined
    await dispatch(
      changeChat({ act: "side-chat", sessionId, initiator }, async () => {
        side = await workspace.startSideChat(sessionId, initiator)
      }),
    )
    return side
  }
}

export function deleteSession({
  sessionId,
  initiator,
  saidBy,
}: {
  sessionId: string
  initiator: Initiator
  saidBy?: "caller"
}): WorkspaceCommand<Promise<ChangeOutcome>> {
  return async (dispatch, getState, { workspace }) => {
    const session = sessionOf(getState().workspace, sessionId)
    if (!session || !knownToSource(session)) return "not-asked"
    const { outcome } = await dispatch(
      changeChat({ act: "delete", sessionId, initiator, saidBy }, () =>
        workspace.delete(sessionId, initiator),
      ),
    )
    return outcome
  }
}

export const signInToProvider =
  (provider: SignInAgent): WorkspaceCommand<Promise<void>> =>
  async (_dispatch, _getState, dependencies) => {
    if (!dependencies.signInToProvider)
      throw new Error("Provider sign-in is unavailable on this host.")
    await dependencies.signInToProvider(provider)
  }

export const providerLoginAvailable =
  (provider: SignInAgent): WorkspaceCommand<Promise<boolean>> =>
  async (_dispatch, _getState, dependencies) =>
    !!dependencies.signInToProvider &&
    (await (dependencies.providerLoginAvailable?.(provider) ?? true))
