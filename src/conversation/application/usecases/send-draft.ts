import { MAX_MESSAGE_TEXT_BYTES, messageTextFits } from "@nessa/client/internal"
import type { SubmissionDiagnostic } from "../../model"
import {
  contentMessage,
  isImageFile,
  messageFiles,
  messageImages,
  MAX_SEND_FILES,
  MAX_SEND_IMAGES,
  MAX_SEND_TOTAL_IMAGE_BYTES,
  type CommandFailure,
  type Conversation,
  type ImageRefusal,
  type MessageContent,
  type UserTurn,
  type ViewPress,
} from "../../model"
import {
  findConversation,
  placedIds,
  replaceConversation,
  takeTurnId,
} from "../internal/ids"
import { expectedAnswer, type AskedDecision } from "../../model/message-answer"
import { notUploaded } from "./release-uploads"
import type { LocalTabs } from "../local-tabs"
import { pickPassedOn, takesImages, type TurnModel } from "../../model/model-pick"

export function beginSend(
  tabs: LocalTabs,
  input: {
    content: MessageContent
    conversationId: string
    executionId: string
    actionId: string
    mode: "queued" | "steering"
    retryTurnId?: string
    besideDraft?: boolean
    answersAsk?: string
    asked?: AskedDecision
    press?: ViewPress
    model?: TurnModel
  },
): LocalTabs {
  const conv = findConversation(tabs, input.conversationId)
  if (!conv) return tabs
  const retry =
    input.retryTurnId === undefined ? undefined : refusedTurn(conv, input.retryTurnId)
  if (input.retryTurnId !== undefined && !retry) return tabs
  const sent = new Set(input.content.flatMap(placedIds))
  if (!input.besideDraft && conv.draft.flatMap(placedIds).some((id) => !sent.has(id)))
    return tabs
  const sendable = messageImages(input.content)
  if (!sendable.ok) return tabs
  const text = contentMessage(input.content)
  const attached = sendable.images.length + messageFiles(input.content).length
  if (!text.trim() && attached === 0) return tabs
  const taken = retry ? { id: retry.id, tabs } : takeTurnId(tabs)
  const answered =
    input.asked &&
    !input.model &&
    expectedAnswer(
      input.asked,
      input.content,
      conv.turns.filter((turn) => turn.id !== retry?.id),
    )
  const userTurn: UserTurn = {
    id: taken.id,
    from: "user",
    content: input.content,
    receipt: input.model ? "waiting" : "sending",
    turnId: input.executionId,
    actionId: input.actionId,
    ...(input.answersAsk === undefined ? {} : { answersAsk: input.answersAsk }),
    ...(input.asked === undefined ? {} : { sentWhileAsked: input.asked.askId }),
    ...(answered ? { answered } : {}),
    ...(input.press === undefined ? {} : { press: input.press }),
    ...(input.model === undefined ? {} : { model: input.model }),
    observedInput: conv.remote?.latestInputId ?? null,
    mode: input.mode,
  }
  return replaceConversation(taken.tabs, {
    ...conv,
    cancellationStatus: undefined,
    turns:
      retry && !input.model
        ? conv.turns.map((turn) => (turn.id === retry.id ? userTurn : turn))
        : [...conv.turns.filter((turn) => turn !== retry), userTurn],
    draft: input.besideDraft ? conv.draft : [],
    draftReset: input.besideDraft ? conv.draftReset : (conv.draftReset ?? 0) + 1,
    ...(input.model
      ? { modelBusyAt: undefined }
      : { phase: "thinking" as const, pending: "" }),
    draftTurn: undefined,
    error: undefined,
    failure: undefined,
    errorTurn: undefined,
  })
}

export function discardFailedTurn(
  tabs: LocalTabs,
  conversationId: string,
  turnId: string,
  withDraft = false,
): LocalTabs {
  const found = findConversation(tabs, conversationId)
  const conv =
    found && withDraft && found.draftTurn === turnId
      ? { ...found, draft: [], draftReset: (found.draftReset ?? 0) + 1 }
      : found
  const discarded = conv && refusedTurn(conv, turnId)
  if (!conv || !discarded) return tabs
  const turns = conv.turns.filter((turn) => turn.id !== turnId)
  const draftTurn = conv.draftTurn === turnId ? undefined : conv.draftTurn
  if (conv.errorTurn !== discarded.id)
    return replaceConversation(tabs, { ...conv, turns, draftTurn })
  const last = [...turns]
    .reverse()
    .find((turn) => turn.from === "user" && turn.receipt === "failed")
  return replaceConversation(tabs, {
    ...conv,
    turns,
    draftTurn,
    error: last?.from === "user" ? last.error : undefined,
    failure: undefined,
    errorTurn: last?.id,
  })
}

export function restoreFailedTurn(
  tabs: LocalTabs,
  conversationId: string,
  turnId: string,
): LocalTabs {
  const conv = findConversation(tabs, conversationId)
  const refused = conv && refusedTurn(conv, turnId)
  if (!conv || !refused || conv.draft.length > 0 || !canSendAgain(conv, turnId))
    return tabs
  return replaceConversation(tabs, {
    ...conv,
    draft: notUploaded(refused.content),
    draftReset: (conv.draftReset ?? 0) + 1,
    draftTurn: turnId,
    turns: conv.turns.map((turn) =>
      turn === refused ? { ...refused, restored: true } : turn,
    ),
  })
}

export function canSendAgain(conv: Conversation, turnId: string): boolean {
  if (conv.draft.length > 0) {
    return (
      conv.draftTurn === turnId &&
      declineReason(conv, { content: conv.draft, retryTurnId: turnId }, true) === null
    )
  }
  const refused = refusedTurn(conv, turnId)
  return (
    !!refused &&
    !refused.restored &&
    refused.content.every((part) => part.type !== "image-reference")
  )
}

function refusedTurn(conv: Conversation, id: string): UserTurn | undefined {
  return conv.turns.find(
    (turn): turn is UserTurn =>
      turn.id === id && turn.from === "user" && turn.receipt === "failed",
  )
}

export function imageRefusalMessage(
  refusal: ImageRefusal,
  canChoosePaths: boolean,
): string {
  switch (refusal.kind) {
    case "unsupported-file":
      return canChoosePaths
        ? `"${refusal.name}" cannot be sent: pasted bytes have no location, and the agent needs one. Drop the file on Nessa or choose it with +, or remove it to send.`
        : `"${refusal.name}" cannot be sent: a browser never says where a file is, and the agent needs that. Remove it to send, or send it from the Nessa app.`
    case "upload-failed":
      return `"${refusal.name}" did not upload; its tile says why. Retry it there or remove it, then send again.`
    case "upload-in-flight":
      return "Images are still uploading. Send again once they finish."
    case "too-many-images":
      return `A message carries up to ${MAX_SEND_IMAGES} images. Remove some to send.`
    case "images-too-large":
      return `A message carries up to ${MAX_SEND_TOTAL_IMAGE_BYTES / (1024 * 1024)} MiB of images in total, as the gateway stores them. Remove some to send.`
    case "too-many-files":
      return `A message points at up to ${MAX_SEND_FILES} files. Remove some to send.`
  }
}

export function submissionRefusalMessage(reason: CommandFailure): string | undefined {
  switch (reason) {
    case "image-input-unsupported":
      return "This agent does not take images, so the message was not sent. It is back in the draft: remove the images to send it."
    case "attachment-not-found":
      return "The gateway no longer holds this message's images — stopping a conversation releases them. The message is back in the draft and its images are uploading again; send once they finish."
    case "attachment-unavailable":
      return "The gateway could not read this message's images, so it was not sent. It is back in the draft and its images are uploading again; send once they finish."
    case "conversation-not-found":
      return "The gateway no longer has this conversation, so the message was not sent. It is back in the draft."
    case "channel-not-found":
      return "The gateway has no such channel, so the conversation was not started. The message is back in the draft; start it in another channel."
    case "conversation-capacity":
      return "The gateway has too many conversations open to take this one. The message is back in the draft; close a conversation or try again shortly."
    case "app-limit-reached":
      return "This app already has as many conversations as it may keep or run, so the message was not sent. It is back in the draft; stop the app in Settings › Plugins or delete some of its conversations, then try again."
    case "conversation-state-unreadable":
      return "Nessa cannot read this conversation's saved state, so the message was not sent. It is back in the draft; start a new conversation to send it."
    case "source-gone":
      return "This conversation's recorded version is no longer at its source, so the message was not sent. It is back in the draft. Other conversations are unchanged."
    case "source-changed":
      return "This conversation's recorded version changed at its source, so the message was not sent. It is back in the draft. Other conversations are unchanged."
    case "conversation-deleted":
      return "This conversation was deleted, so the message was not sent. It is back in the draft; start a new conversation to send it."
    case "context-not-restored":
      return "The agent could not reopen this chat's saved session, so the message was not sent. It is back in the draft; start fresh to go on in a new session that is given the earlier turns."
    case "selection-changed":
      return "The model changed in another window. Your message is back in the draft."
    case "question-changed":
      return "That question is no longer waiting, so your answer was not sent."
    case "model-unavailable":
      return "This gateway cannot run the model selected for this conversation. The message is back in the draft; choose an available model."
    case "model-not-offered":
      return "The agent's account does not offer the model selected for this conversation, so the message was not sent. It is back in the draft; choose a model the picker offers."
    case "view-changed":
    case "share-comment-only":
    case "agent-not-configured":
    case "agent-unsupported":
    case "agent-unavailable":
    case "conversations-not-configured":
    case "agent-startup-deadline":
    case "agent-exited":
    case "agent-sign-in-required":
    case "sandbox-unavailable":
    case "environment-not-configured":
    case "environment-unavailable":
    case "approval-mode-unavailable":
    case "approval-mode-not-applied":
    case "approval-mode-uncertain":
    case "approval-request-conflict":
    case "turn-running":
    case "not-connected":
    case "invalid-request":
    case "attachment-cleanup-unavailable":
    case "conversation-erasure-incomplete":
    case "deletion-unrecorded":
      return undefined
  }
}

export function pressRefusalMessage(reason: CommandFailure): string {
  return reason === "view-changed"
    ? "That card changed first, so your answer was not sent."
    : "Your answer was not sent. You can press the button again."
}

export function refusalReleasesImages(reason: CommandFailure): boolean {
  return reason === "attachment-not-found" || reason === "attachment-unavailable"
}

export type DraftDecline = {
  kind: string
  message?: string
  askAgain?: boolean
}

export function draftMessage(
  conv: Conversation,
  content: MessageContent,
  besideDraft = false,
): MessageContent {
  return [
    ...content.filter((part) => part.type === "text" || part.type === "pasted-text"),
    ...(besideDraft ? content : conv.draft).filter(
      (part) =>
        part.type === "quote" || part.type === (besideDraft ? "image-reference" : "file"),
    ),
  ]
}

function isImagePart(part: MessageContent[number]): boolean {
  if (part.type === "file") return isImageFile(part.resource.mimeType)
  return part.type === "image-reference"
}

export function declineReason(
  conv: Conversation,
  input: {
    content: MessageContent
    connected?: boolean
    retryTurnId?: string
    besideDraft?: boolean
  },
  canChoosePaths: boolean,
): DraftDecline | null {
  if (input.retryTurnId !== undefined && !refusedTurn(conv, input.retryTurnId))
    return {
      kind: "stale-retry",
      message: "This message is no longer waiting to be sent again.",
    }
  if (input.connected === false)
    return {
      kind: "not-connected",
      message: "Not connected to the gateway yet. Your draft has been kept.",
    }
  if (conv.serverConversationId && conv.readError !== undefined)
    return {
      kind: "view-unavailable",
      message: "This conversation could not be refreshed. Your draft has been kept.",
      askAgain: true,
    }
  const held = new Set(
    conv.draft.flatMap((part) => (part.type === "file" ? [part.placementId] : [])),
  )
  if (input.content.some((part) => part.type === "file" && !held.has(part.placementId)))
    return {
      kind: "unknown-attachment",
      message: "An attachment is no longer in this draft. Attach it again.",
    }
  const content = draftMessage(conv, input.content, input.besideDraft)
  const imageInput = takesImages(conv)
  if (imageInput === false && content.some(isImagePart))
    return {
      kind: "image-input-unsupported",
      message:
        "This agent does not take images. Remove them to send; your draft has been kept.",
    }
  const sendable = messageImages(content)
  if (!sendable.ok)
    return {
      kind: sendable.refusal.kind,
      message: imageRefusalMessage(sendable.refusal, canChoosePaths),
    }
  const text = contentMessage(content)
  if (!text.trim() && sendable.images.length === 0 && messageFiles(content).length === 0)
    return { kind: "empty-draft" }
  const paths = messageFiles(content).map(({ path }) => path)
  if (!messageTextFits(text, paths))
    return {
      kind: "message-too-large",
      message: `A message holds up to ${MAX_MESSAGE_TEXT_BYTES / 1024} KB of text, a little less when it is full of quotes and line breaks. Shorten it to send; your draft has been kept.`,
    }
  if (sendable.images.length === 0) return null
  if (imageInput === undefined)
    return {
      kind: "image-input-unknown",
      message: "Still checking whether this agent takes images. Send again in a moment.",
      askAgain: true,
    }
  return null
}

export type SendOutcome = { kind: "uncertain" } | { kind: "refused"; reupload: boolean }

export function failSend(
  tabs: LocalTabs,
  conversationId: string,
  executionId: string,
  detail: string,
  outcome: SendOutcome,
  failure?: CommandFailure,
  diagnostic?: SubmissionDiagnostic,
): LocalTabs {
  const uncertain = outcome.kind === "uncertain"
  const reupload = outcome.kind === "refused" && outcome.reupload
  const conv = findConversation(tabs, conversationId)
  if (!conv) return tabs
  const noLongerAsked = failure === "question-changed" || failure === "view-changed"
  const failedTurn = conv.turns.find(
    (turn) =>
      turn.from === "user" &&
      turn.turnId === executionId &&
      (turn.receipt === "sending" ||
        turn.receipt === "waiting" ||
        (noLongerAsked && turn.receipt === "unknown")),
  )
  if (failedTurn?.from !== "user") return tabs
  const unwanted = noLongerAsked || (!uncertain && failedTurn.press !== undefined)
  const recoveredDraft =
    !uncertain &&
    !unwanted &&
    conv.draft.length === 0 &&
    failedTurn?.from === "user" &&
    failedTurn.content.every((part) => part.type !== "image-reference")
      ? reupload
        ? notUploaded(failedTurn.content)
        : failedTurn.content
      : conv.draft
  const otherWork =
    conv.remote?.running ||
    !!conv.remote?.pending.length ||
    conv.turns.some(
      (turn) =>
        turn.from === "user" &&
        turn.turnId !== executionId &&
        ["sending", "accepted", "queued", "unknown"].includes(turn.receipt),
    )
  return replaceConversation(tabs, {
    ...(uncertain || otherWork ? conv : { ...conv, phase: "idle" as const }),
    error: detail,
    failure,
    errorTurn: unwanted ? undefined : failedTurn.id,
    draft: recoveredDraft,
    draftTurn: recoveredDraft === conv.draft ? conv.draftTurn : failedTurn.id,
    draftReset:
      recoveredDraft === conv.draft ? conv.draftReset : (conv.draftReset ?? 0) + 1,
    turns: unwanted
      ? conv.turns.filter((turn) => turn !== failedTurn)
      : pickPassedOn(conv.turns, failedTurn).map((turn) =>
          turn.from === "user" &&
          turn.turnId === executionId &&
          (turn.receipt === "sending" || turn.receipt === "waiting")
            ? {
                ...turn,
                receipt: uncertain ? "unknown" : "failed",
                error: detail,
                diagnostic,
                failure,
                ...(recoveredDraft === conv.draft ? {} : { restored: true }),
              }
            : turn,
        ),
  })
}

export function sendWaitingTurn(
  tabs: LocalTabs,
  conversationId: string,
  executionId: string,
): LocalTabs {
  const conv = findConversation(tabs, conversationId)
  const isSent = (turn: Conversation["turns"][number]) =>
    turn.from === "user" && turn.turnId === executionId && turn.receipt === "waiting"
  if (!conv?.turns.some(isSent)) return tabs
  return replaceConversation(tabs, {
    ...conv,
    phase: "thinking",
    pending: "",
    turns: conv.turns.map((turn) =>
      turn.from === "user" && isSent(turn)
        ? {
            ...turn,
            receipt: "sending",
            observedInput: conv.remote?.latestInputId ?? null,
          }
        : turn,
    ),
  })
}

export function reattemptSend(
  tabs: LocalTabs,
  conversationId: string,
  executionId: string,
): LocalTabs {
  const conv = findConversation(tabs, conversationId)
  if (!conv) return tabs
  return replaceConversation(tabs, {
    ...conv,
    turns: conv.turns.map((turn) =>
      turn.from === "user" && turn.turnId === executionId && turn.receipt === "unknown"
        ? { ...turn, observedInput: conv.remote?.latestInputId ?? null }
        : turn,
    ),
  })
}
