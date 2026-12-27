import type { Companion, CompanionToRemove } from "../../model/companion"
import { addListener, type UnknownAction } from "@reduxjs/toolkit"
import type { DesktopStore } from "../../../store"
import type { SignInAgent } from "../../../../provider-authentication/model/recovery"
/**
 * The session commands: what the source is asked to do to a session — send,
 * answer, stop, pin, archive, rename, delete — and whether this host can
 * open a provider's login. Re-exported by `commands.ts`, the one list.
 */
import {
  acceptSelection,
  applyStagedModel,
  modelChanging,
  retryModelRefresh,
  selectionForMessage,
  modelUnsettled,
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
import { sameSelection } from "../../model/model-choice"
import type { ModelRef } from "../../model/workspace-index"
import type { TranscriptQuestion } from "../../model/transcript"
import type { ArtifactAsk } from "../../model/artifacts"
import {
  draftImagesRefusal,
  draftKind,
  type DraftImage,
  type DraftImageLimits,
  type DraftImageRefusal,
} from "../../model/draft-images"
import {
  quotedMessageText,
  quotedPassageOf,
  type QuotedSelectionRefusal,
} from "../../model/quoted-selections"
import { composerQuoteRefusal } from "../../application/usecases/sessions"
import {
  IMAGE_ATTACHMENT_TYPES,
  MAX_IMAGE_ATTACHMENT_BYTES,
  MAX_MESSAGE_IMAGE_BYTES,
  MAX_MESSAGE_FILES,
  MAX_MESSAGE_IMAGES,
  MAX_MESSAGE_TEXT_BYTES,
  MAX_UPLOAD_BYTES,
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
  type ComposerDraft,
  type ComposerSelection,
  type WorkspaceState,
} from "../../application/workspace-state"
import { accessToStart } from "../../application/usecases/access"
import type { AccessMode } from "../../model/access"
import type { WorkspaceCommand } from "./commands"
import {
  profileBindingAnswered,
  readChatProfiles,
  profileToBindNow,
  profileTurnNow,
  chatProfilesSettled,
  teamChat,
  startsIn,
} from "./profile-commands"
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
  sendFailed,
} = workspaceActions

/** Local drafts and unconfirmed sessions still need a channel in the current index. */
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

/**
 * Asks the source to take a message already in the outbox. While the source
 * has not spoken of the session — it began here, at revision 0 — the message
 * carries what the session starts with, which the source takes once however
 * often it is sent. A refusal marks the message as not sent, with the reason.
 */
function deliver(
  sessionId: string,
  message: TurnMessage,
  model: ModelRef,
  initiator: Initiator,
): WorkspaceCommand<Promise<SendOutcome>> {
  return async (dispatch, getState, { workspace, newId }) => {
    const asked = sessionOf(getState().workspace, sessionId)
    if (asked && !knownToSource(asked)) await dispatch(chatProfilesSettled(sessionId))
    const state = getState().workspace
    const session = sessionOf(state, sessionId)
    const stillHeld = () => holdsOutboxEntry(getState().workspace, sessionId, message)
    if (!session || !holdsOutboxEntry(state, sessionId, message)) return "not-asked"
    if (dispatch(refuseStaleAnswer(sessionId, message))) return "stale"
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
    // The index may have removed a local session's channel while the model
    // step yielded. Check at the effect boundary, not only at command entry.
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
    // Captured by this message: a pick after it is the newer word, not this one.
    if (starting?.by === "person")
      dispatch(accessCaptured({ sessionId, mode: starting.mode }))
    if (starting?.by === "profile") dispatch(accessChoiceDropped({ sessionId }))
    if (!stillHeld()) return "not-asked"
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
            },
      })
    try {
      try {
        await ask(starting?.mode)
      } catch (error) {
        // The window's starting access is a floor nobody picked: a model that
        // does not offer it starts at the source's own default instead.
        if (
          starting?.by !== "window" ||
          !(error instanceof WorkspaceSourceError) ||
          error.diagnostic?.code !== "approval_mode_unavailable"
        )
          throw error
        if (!stillHeld()) return "not-asked"
        await ask(undefined)
      }
      if (stillHeld()) dispatch(messageDelivered({ sessionId, messageId: message.id }))
      return "sent"
    } catch (error) {
      const reason = failureReason(error)
      const uncertain =
        message.expectedAskId !== undefined && error instanceof WorkspaceSourceError
          ? error.uncertain
          : undefined
      const outcome = messageOutcome(reason, uncertain)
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
                ? error.diagnostic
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

/**
 * What became of a message, so a caller can tell what it did: `sent` and
 * taken, `refused` or `unknown` (`outcomeOf`) — the message stays in the
 * outbox, marked not sent — or `not-asked`: nothing to send, or no session
 * or draft to send it to.
 */
export type SendOutcome =
  "sent" | "refused" | "unknown" | "not-asked" | "waiting" | "stale" | "too-long"

export const messageTooLong = (text: string): boolean =>
  text.length > MAX_MESSAGE_TEXT_BYTES ||
  new TextEncoder().encode(text).length > MAX_MESSAGE_TEXT_BYTES

function messageOutcome(reason: WorkspaceFailureReason, uncertain?: boolean) {
  if (uncertain) return "unknown"
  if (reason === "not-waiting") return "stale"
  return uncertain === false ? "refused" : outcomeOf(reason)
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

/**
 * Sends a message. It shows at once in the outbox, marked as sending; a draft
 * starts with it. The source's own updates then carry the reply; a refused
 * message stays, to be sent again or let go.
 */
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
}: {
  sessionId: string
  artifact?: ArtifactAsk
  /**
   * The message's id, when the caller follows the turn it starts (the turn's
   * execution id is the message's); otherwise a new one.
   */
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
    if (messageTooLong(content)) return "too-long"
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
      id: messageId ?? newId(),
      role: "user",
      at: now(),
      parts: [{ kind: "text", text: content }],
      ...(spoken ? { spoken: true as const } : {}),
      ...(artifact ? { artifact } : {}),
      ...(team ? { defaultProfileRequestId: newId() } : {}),
      delivery: { state: "sending" },
    }
    dispatch(messageSent({ sessionId, message, initiator, selection }))
    const admitted = entry(getState().workspace.outbox, sessionId)?.find(
      (row) => row.id === message.id && !previous?.includes(row),
    )
    if (!admitted) return "not-asked"
    return dispatch(deliverOnStagedModel(sessionId, admitted, model, initiator))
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

/** A message's attachment bounds, as the message contract sets them. */
export const DRAFT_IMAGE_LIMITS: DraftImageLimits = {
  images: MAX_MESSAGE_IMAGES,
  bytes: MAX_IMAGE_ATTACHMENT_BYTES,
  totalBytes: MAX_MESSAGE_IMAGE_BYTES,
  types: IMAGE_ATTACHMENT_TYPES,
  files: MAX_MESSAGE_FILES,
  fileBytes: MAX_UPLOAD_BYTES,
}

/**
 * Puts `files` — pasted into a session's composer or picked with its Attach
 * button — on its next message: each of the image encodings as an image, any
 * other file as a file. All of them or none: answers why none were taken, or
 * `null` once they are on it (or nothing was offered).
 */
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
      // A pasted screenshot can come with no name of its own.
      name: uploadedFileName(file.name, kind === "image" ? "Pasted image" : "File"),
      mimeType,
      size: file.size,
      url: URL.createObjectURL(file),
    }))
    dispatch(composerImagesAdded({ sessionId, images }))
    // A session the window does not hold took none: nobody will name these.
    const kept = new Set(
      (entry(getState().workspace.composerImages, sessionId) ?? []).map(
        (image) => image.url,
      ),
    )
    for (const image of images) if (!kept.has(image.url)) URL.revokeObjectURL(image.url)
    return null
  }
}

/** Takes one image off a session's next message. */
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
    const current = viewSelection(state, sessionId)
    const changing =
      message.selection &&
      (message.attempt ||
        modelUnsettled(state, sessionId) ||
        !current ||
        !sameSelection(current, message.selection))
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

/**
 * Sends a refused message again, in its place and under its id, so a source
 * that did take it the first time takes it once.
 */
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

/**
 * What became of an answer to an approval, so a caller — an agent above all —
 * can tell what it did: `sent` and taken; `refused` by the source (the pane
 * says why while it shows the session); `unknown` when it is not known to be
 * taken (`outcomeOf`); `answering` already, a first answer on
 * its way; or `not-asked` — the window holds no such approval: the session is
 * not on screen (`onScreen`: in a pane or in the open overview), or its
 * conversation has moved on. Nothing is sent
 * then, and the source records nothing, since nothing was asked of it.
 */
export type AnswerOutcome = "sent" | "refused" | "unknown" | "answering" | "not-asked"

/**
 * A call that failed, as its caller hears it: `unknown` for `unavailable`
 * (what that covers is `failure.ts`'s to say), `refused` for every other
 * reason. The source's updates say what became of it.
 */
function outcomeOf(reason: WorkspaceFailureReason): "refused" | "unknown" {
  return reason === "unavailable" ? "unknown" : "refused"
}

/**
 * Answers the approval named — the one seen. An approval the conversation no
 * longer asks, replaced meanwhile by another, is not answered: nobody has
 * seen the new one.
 */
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
    // Only an approval on screen is answered: one a pane, the open overview or a list card shows.
    const seen =
      onScreen(state, sessionId) ||
      (shownIn === "browser-tab" && approval?.browser !== undefined)
    if (!seen || !approval) return "not-asked"
    // One answer to an approval at a time: a second waits until the first is refused.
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

/**
 * Allows what the session's agent is waiting to run: this once, or always.
 * Who decided goes with it — the person at the window's controls, or an agent
 * — for the source's record of the decision.
 */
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
  /** The option the person chose. Two of one choice stay distinct by this. */
  optionId: string
  shownIn?: ApprovalPlace
}): WorkspaceCommand<Promise<AnswerOutcome>> {
  return answer(sessionId, approvalId, shownIn, ({ workspace }) =>
    workspace.approve(sessionId, approvalId, scope, initiator, optionId),
  )
}

/** Reads again, now, a review whose content could not be read. */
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

/**
 * What became of an answer to a question the agent asked. `sent` once the
 * source has taken it. `not-asked` when this window is not showing that
 * question. `refused` when the source declined it, `unknown` when it is not
 * known to have been taken. `different` when another answer to this ask is
 * already on its way: that send is left alone, and this one is not reported
 * as delivered. A second card joins only when its choices and initiator
 * match the send already on its way, and then receives that same outcome.
 * The question leaves when a later read omits it.
 */
export type QuestionOutcome =
  | { readonly status: "sent" }
  | { readonly status: "not-asked" }
  | { readonly status: "different" }
  | { readonly status: "refused"; readonly reason: WorkspaceFailureReason }
  | { readonly status: "unknown"; readonly reason: WorkspaceFailureReason }

/**
 * Answers a question the session's agent is waiting on, or declines it
 * (`choices` null). Only a question on screen is answered. The card keeps
 * its own busy state; whether a send is already on its way belongs to this
 * store's `questionFlights`. The same choices and initiator join that send,
 * so a second card hears the refusal and can try again. A different answer
 * does not.
 */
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
  /** The question's own key, as the source gave it (`TranscriptQuestion.key`). */
  key?: string
}): WorkspaceCommand<Promise<QuestionOutcome>> {
  return async (_dispatch, getState, { workspace, questionFlights }) => {
    const state = getState().workspace
    // Only the question on screen, read whole: one still loading offers no
    // answer, and one asked again under the same identities has another key.
    // Or the one the Decisions queue shows, from the session's list row.
    const same = (question: TranscriptQuestion) =>
      question.executionId === executionId &&
      question.questionId === questionId &&
      question.key === key &&
      question.loading === undefined
    const shown =
      onScreen(state, sessionId) &&
      entry(state.transcripts, sessionId)?.questions?.some(same) === true
    const queued = entry(state.sessions, sessionId)?.questions?.some(same) === true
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

/** Refuses what the session's agent is waiting to run. */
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
  /** The option the person chose. */
  optionId: string
  shownIn?: ApprovalPlace
}): WorkspaceCommand<Promise<AnswerOutcome>> {
  return answer(sessionId, approvalId, shownIn, ({ workspace }) =>
    workspace.deny(sessionId, approvalId, initiator, optionId),
  )
}

/**
 * What became of a pin or an archive asked of the source: `sent` and taken;
 * `refused` (logged); `unknown` when it is not known to be taken (`outcomeOf`); or
 * `not-asked` — nothing to change, or a session the source has not spoken
 * of. Each call answers for itself: of two archives of
 * one session asked at once, the second is `refused` as `unknown-session`
 * once the first has taken it; two pins asked at once are both `sent`, and
 * both on the source's record.
 */
export type ChangeOutcome = "sent" | "refused" | "unknown" | "not-asked"

/**
 * Stops the turn a session's agent is at work on, saying who asked for the
 * source's record. Only a session on screen, or the one held off screen (a
 * voice call talks to it: the person asked it to stop by voice), whose
 * conversation shows a turn at work is asked (`atWork`); the conversation that no longer runs arrives
 * as the source's update, and a refusal leaves it as it was.
 */
export function stopTurn({
  sessionId,
  initiator,
}: {
  sessionId: string
  initiator: Initiator
}): WorkspaceCommand<Promise<ChangeOutcome>> {
  return async (_dispatch, getState, { workspace }) => {
    const state = getState().workspace
    const asked = onScreen(state, sessionId) || state.heldSession === sessionId
    if (!asked || !atWork(entry(state.transcripts, sessionId))) return "not-asked"
    try {
      await workspace.stop(sessionId, initiator)
      return "sent"
    } catch (error) {
      const reason = failureReason(error)
      console.warn("Could not stop a turn", sessionId, reason)
      return outcomeOf(reason)
    }
  }
}

/**
 * Leaves a note in a chat shared with the person to comment on: its owner
 * sees it and its agent is never handed it. The note clears from the field
 * once the gateway keeps it, unless the person typed on meanwhile; a
 * refusal leaves the text to send again.
 */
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

/**
 * Pins a session to the top of its channel's list, or unpins it, saying who
 * asked for the source's record. The pin shows when the source's update says
 * so; a refusal leaves it as it was.
 */
export function pinSession({
  sessionId,
  pinned,
  initiator,
}: {
  sessionId: string
  pinned: boolean
  initiator: Initiator
}): WorkspaceCommand<Promise<ChangeOutcome>> {
  return async (_dispatch, getState, { workspace }) => {
    const session = sessionOf(getState().workspace, sessionId)
    if (!session || session.pinned === pinned || !knownToSource(session))
      return "not-asked"
    try {
      await workspace.setPinned(sessionId, pinned, initiator)
      return "sent"
    } catch (error) {
      const reason = failureReason(error)
      console.warn("Could not pin a session", sessionId, reason)
      return outcomeOf(reason)
    }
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

/**
 * Archives a session, saying who asked for the source's record. The source
 * reports the removal, and that update takes it out of the lists and closes
 * its pane, or starts the last over. A session the source has not spoken of
 * is not archived: it is let go by discarding its unsent message. A refusal
 * leaves the session where it is.
 */
export function archiveSession({
  sessionId,
  initiator,
}: {
  sessionId: string
  initiator: Initiator
}): WorkspaceCommand<Promise<ChangeOutcome>> {
  return async (_dispatch, getState, { workspace }) => {
    const session = sessionOf(getState().workspace, sessionId)
    if (!session || !knownToSource(session)) return "not-asked"
    try {
      await workspace.archive(sessionId, initiator)
      return "sent"
    } catch (error) {
      const reason = failureReason(error)
      console.warn("Could not archive a session", sessionId, reason)
      return outcomeOf(reason)
    }
  }
}

/**
 * Renames a session to what the person typed, saying who asked for the
 * source's record. The new title shows when the source's update says so;
 * what it keeps of the typed text, nothing among it, is the source's to say.
 */
export function renameSession({
  sessionId,
  title,
  initiator,
}: {
  sessionId: string
  title: string
  initiator: Initiator
}): WorkspaceCommand<Promise<ChangeOutcome>> {
  return async (_dispatch, getState, { workspace }) => {
    const session = sessionOf(getState().workspace, sessionId)
    if (!session || !knownToSource(session)) return "not-asked"
    try {
      await workspace.rename(sessionId, title, initiator)
      return "sent"
    } catch (error) {
      const reason = failureReason(error)
      console.warn("Could not rename a session", sessionId, reason)
      return outcomeOf(reason)
    }
  }
}

/**
 * Forks a session, saying who asked for the source's record, and opens the
 * new one in the focused pane once its summary has arrived. The new
 * session's transcript, its copied turns and the line after them, is the
 * source's to say. A session the source has not spoken of is not asked.
 */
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
    try {
      const forked = await workspace.fork(sessionId, initiator)
      dispatch(workspaceActions.openSession({ sessionId: forked }))
      return "sent"
    } catch (error) {
      const reason = failureReason(error)
      console.warn("Could not fork a session", sessionId, reason)
      return outcomeOf(reason)
    }
  }
}

/**
 * Deletes a session for good, saying who asked for the source's record. As
 * for an archive, the source's removal takes it out of the lists; a session
 * the source has not spoken of is not asked, and a refusal leaves it where it
 * is. The person has confirmed it first (`ui/session-row-actions.tsx`).
 */
export function deleteSession({
  sessionId,
  initiator,
}: {
  sessionId: string
  initiator: Initiator
}): WorkspaceCommand<Promise<ChangeOutcome>> {
  return async (_dispatch, getState, { workspace }) => {
    const session = sessionOf(getState().workspace, sessionId)
    if (!session || !knownToSource(session)) return "not-asked"
    try {
      await workspace.delete(sessionId, initiator)
      return "sent"
    } catch (error) {
      const reason = failureReason(error)
      console.warn("Could not delete a session", sessionId, reason)
      return outcomeOf(reason)
    }
  }
}

/** Opens a provider's login, leaving the failed turn and its recovery notice intact. */
export const signInToProvider =
  (provider: SignInAgent): WorkspaceCommand<Promise<void>> =>
  async (_dispatch, _getState, dependencies) => {
    if (!dependencies.signInToProvider)
      throw new Error("Provider sign-in is unavailable on this host.")
    await dependencies.signInToProvider(provider)
  }

/** Read the injected host's login capability without attempting a launch. */
export const providerLoginAvailable =
  (provider: SignInAgent): WorkspaceCommand<Promise<boolean>> =>
  async (_dispatch, _getState, dependencies) =>
    !!dependencies.signInToProvider &&
    (await (dependencies.providerLoginAvailable?.(provider) ?? true))
