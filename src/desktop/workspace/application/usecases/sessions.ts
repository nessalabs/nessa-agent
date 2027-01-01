import type { FailureDiagnostic } from "../../model/failure"
import { sameSelection } from "../../../../chat-core"
import type { ModelChoice, ModelSettlement } from "../../model/model-choice"
import type { Initiator } from "../ports"
import type { WorkspaceFailureReason } from "../../model/failure"
import { knownToSource } from "../../model/revision"
import { parseQualifiedId } from "../../model/gateway-id"
import { sameModel, type ModelRef } from "../../model/workspace-index"
import { startSession } from "../../model/session-lifecycle"
import { messageText, type TurnMessage } from "../../model/transcript"
import { isUnconfirmed } from "../../model/kept-draft"
import {
  draftImagesRefusal,
  imagesLine,
  isFileLost,
  type DraftImage,
  type DraftImageLimits,
} from "../../model/draft-images"
import {
  quotedMessageLine,
  quotedMessageOf,
  quotedComment,
  quotedMessageText,
  quotedSelectionRefusal,
  type QuotedPassage,
  type QuotedSelection,
  type QuotedSelectionRefusal,
} from "../../../../conversation"
import { paneCount, removePane } from "../../../split-panes/model/pane-layout"
import {
  channelOf,
  draftOf,
  draftModel,
  entry,
  forgetSession,
  forgetSessionKeepingInput,
  isSpeaking,
  paneShowingSession,
  sessionOf,
  without,
  withPanes,
  withSession,
  type ComposerSelection,
  type WorkspaceState,
} from "../workspace-state"
import { choicesAtStart } from "./chat-base"
import { withExpectedAnswer } from "./expected-answer"
import { draftHome } from "./panes"

function startingRun(state: WorkspaceState, sessionId: string): WorkspaceState {
  const session = sessionOf(state, sessionId)
  return session && !knownToSource(session) && session.status !== "running"
    ? withSession(state, { ...session, status: "running" })
    : state
}

export function messageSent(
  state: WorkspaceState,
  {
    sessionId,
    message,
    initiator,
    selection,
  }: {
    sessionId: string
    message: TurnMessage
    initiator: Initiator
    selection?: ComposerSelection
  },
): WorkspaceState {
  const draft = draftOf(state, sessionId)
  if (!draft && !sessionOf(state, sessionId)) return state
  if (message.role !== "user") return state
  const startsOn = draft && draftModel(state, draft)
  if (draft && !startsOn) return state
  const outbox = entry(state.outbox, sessionId) ?? []
  if (outbox.some((row) => row.id === message.id)) return state
  const liveDraft = entry(state.composerText, sessionId)
  const liveImages = entry(state.composerImages, sessionId) ?? []
  const liveQuotes = entry(state.composerQuotes, sessionId) ?? []
  const quoted = selection?.quoteIds ? liveQuotes : []
  if (
    selection &&
    (initiator !== "person" ||
      message.spoken ||
      isSpeaking(state, sessionId) ||
      liveDraft?.revision !== selection.draft?.revision ||
      liveDraft?.text !== selection.draft?.text ||
      messageText(message) !== quotedMessageText(quoted, selection.draft?.text ?? "") ||
      !sameIds(liveImages, selection.imageIds) ||
      !sameIds(liveQuotes, selection.quoteIds))
  )
    return state
  const attached = selection?.imageIds ? liveImages : []
  const { localImages: _ignored, ...sent } =
    initiator === "person" ? withExpectedAnswer(state, sessionId, message) : message
  const started =
    draft && startsOn
      ? withSession(
          {
            ...state,
            drafts: without(state.drafts, sessionId),
            chosenModels: draft.model
              ? { ...state.chosenModels, [sessionId]: draft.model }
              : state.chosenModels,
            baseChoices: choicesAtStart(state, sessionId),
          },
          startSession(
            draft,
            startsOn,
            quotedMessageLine(messageText(message)) || imagesLine(attached),
            message.at,
          ),
        )
      : startingRun(state, sessionId)
  return {
    ...started,
    turnAsked: started.turnAsked?.sessionId === sessionId ? null : started.turnAsked,
    composerSpeech: selection
      ? without(started.composerSpeech, sessionId)
      : started.composerSpeech,
    composerText: selection?.draft
      ? without(started.composerText, sessionId)
      : started.composerText,
    composerImages: attached.length
      ? without(started.composerImages, sessionId)
      : started.composerImages,
    composerQuotes: quoted.length
      ? without(started.composerQuotes, sessionId)
      : started.composerQuotes,
    composerMessages:
      entry(started.composerMessages, sessionId)?.id === message.id
        ? without(started.composerMessages, sessionId)
        : started.composerMessages,
    outbox: {
      ...started.outbox,
      [sessionId]: [
        ...outbox,
        {
          ...sent,
          ...(attached.length ? { localImages: attached } : {}),
          ...(quoted.some(({ pictureId }) => pictureId !== undefined)
            ? { quotePictures: quoted.map(({ pictureId }) => pictureId ?? null) }
            : {}),
          observedInput: entry(state.transcripts, sessionId)?.latestInputId ?? null,
        },
      ],
    },
  }
}

function withSent(
  state: WorkspaceState,
  sessionId: string,
  messageId: string,
  change: (message: TurnMessage) => TurnMessage | null,
): WorkspaceState {
  const sent = entry(state.outbox, sessionId)
  const index = sent?.findIndex((message) => message.id === messageId) ?? -1
  if (!sent || index < 0) return state
  const changed = change(sent[index])
  if (changed === sent[index]) return state
  const rest = sent.flatMap((message, at) =>
    at !== index ? [message] : changed ? [changed] : [],
  )
  return {
    ...state,
    outbox:
      rest.length > 0
        ? { ...state.outbox, [sessionId]: rest }
        : without(state.outbox, sessionId),
  }
}

export function modelChoiceAsked(
  state: WorkspaceState,
  sessionId: string,
  choice: Extract<ModelChoice, { state: "asking" }>,
): WorkspaceState {
  const message = entry(state.outbox, sessionId)?.find(
    (row) => row.id === choice.messageId,
  )
  if (
    !message?.selection ||
    message.delivery?.state !== "sending" ||
    !sameSelection(message.selection, choice.selection)
  )
    return state
  return {
    ...withSent(state, sessionId, choice.messageId, (row) => ({
      ...row,
      attempt: choice.attempt,
    })),
    modelChoices: { ...state.modelChoices, [sessionId]: choice },
    confirmedAsk: without(state.confirmedAsk, sessionId),
  }
}

export function modelChoiceSettled(
  state: WorkspaceState,
  sessionId: string,
  choice: ModelSettlement,
): WorkspaceState {
  const asking = entry(state.modelChoices, sessionId)
  if (
    asking?.state !== "asking" ||
    asking.messageId !== choice.messageId ||
    asking.attempt.requestId !== choice.attempt.requestId ||
    asking.attempt.method !== choice.attempt.method ||
    !sameSelection(asking.selection, choice.selection)
  )
    return state
  const messages = entry(state.outbox, sessionId)
  if (
    !messages?.some(
      (row) =>
        row.id === choice.messageId &&
        row.delivery?.state === "sending" &&
        row.selection &&
        sameSelection(row.selection, asking.selection) &&
        row.attempt?.requestId === asking.attempt.requestId &&
        row.attempt.method === asking.attempt.method,
    )
  )
    return state
  const modelChoices =
    choice.state === "confirmed"
      ? without(state.modelChoices, sessionId)
      : { ...state.modelChoices, [sessionId]: choice }
  if (choice.state === "unknown") return { ...state, modelChoices }
  const settled = messages.map((row) => {
    if (
      row.attempt?.requestId !== choice.attempt.requestId ||
      row.attempt.method !== choice.attempt.method ||
      !row.selection ||
      !sameSelection(row.selection, choice.selection)
    )
      return row
    const { attempt: _attempt, ...sent } = row
    return sent
  })
  return {
    ...state,
    outbox: { ...state.outbox, [sessionId]: settled },
    modelChoices,
  }
}

export function messageWaiting(
  state: WorkspaceState,
  {
    sessionId,
    messageId,
    delivery,
  }: {
    sessionId: string
    messageId: string
    delivery: Extract<NonNullable<TurnMessage["delivery"]>, { state: "waiting" }>
  },
): WorkspaceState {
  return withSent(state, sessionId, messageId, (row) =>
    row.delivery?.state === "sending" ? { ...row, queued: true, delivery } : row,
  )
}

export function messageDelivered(
  state: WorkspaceState,
  { sessionId, messageId }: { sessionId: string; messageId: string },
): WorkspaceState {
  return withSent(state, sessionId, messageId, (message) => {
    if (message.delivery?.state !== "sending" && !isUnconfirmed(message)) return message
    const { delivery: _delivered, ...delivered } = message
    return delivered
  })
}

export function sendFailed(
  state: WorkspaceState,
  {
    sessionId,
    messageId,
    reason,
    diagnostic,
    model,
    failureAt,
  }: {
    sessionId: string
    messageId: string
    reason: WorkspaceFailureReason
    diagnostic?: FailureDiagnostic
    model?: ModelRef
    failureAt?: "selection" | "refresh" | "answer-unconfirmed"
  },
): WorkspaceState {
  const delivery = {
    state: "failed" as const,
    reason,
    diagnostic,
    model,
    ...(failureAt === "refresh" ? { selectionApplied: true as const } : {}),
    ...(failureAt === "answer-unconfirmed" ? { answerUnconfirmed: true as const } : {}),
  }
  const sent = entry(state.outbox, sessionId)
  const index = sent?.findIndex((row) => row.id === messageId) ?? -1
  if (!sent || index < 0) return state
  const message = sent[index]
  let end = index + 1
  if (
    (failureAt === "selection" || diagnostic?.code === "selection_changed") &&
    message.selection
  ) {
    while (end < sent.length) {
      const next = sent[end]
      if (
        next.delivery?.state !== "waiting" ||
        next.selectionIntent !== "guard" ||
        !next.selection ||
        !sameSelection(next.selection, message.selection)
      )
        break
      end++
    }
  }
  const active = entry(state.modelChoices, sessionId)
  const marked = {
    ...state,
    outbox: {
      ...state.outbox,
      [sessionId]: sent.map((row, at) =>
        at >= index && at < end ? { ...row, delivery } : row,
      ),
    },
    ...(diagnostic?.code === "selection_changed" &&
    model &&
    message.selection &&
    (!active || active.state === "refused" || active.state === "superseded")
      ? {
          modelChoices: {
            ...state.modelChoices,
            [sessionId]: {
              state: "superseded" as const,
              messageId,
              model,
              selection: message.selection,
            },
          },
        }
      : {}),
  }
  const session = sessionOf(marked, sessionId)
  return session &&
    !knownToSource(session) &&
    session.status === "running" &&
    !mayBegin(marked, sessionId)
    ? withSession(marked, { ...session, status: "idle" })
    : marked
}

export function messageResent(
  state: WorkspaceState,
  { sessionId, messageId }: { sessionId: string; messageId: string },
): WorkspaceState {
  const resent = withSent(state, sessionId, messageId, (message) =>
    message.delivery?.state === "failed" || message.delivery?.state === "waiting"
      ? {
          ...withExpectedAnswer(state, sessionId, message),
          ...(message.delivery.state === "failed" &&
          message.selectionIntent &&
          !message.delivery.selectionApplied
            ? { selectionIntent: "retry" as const }
            : {}),
          observedInput: entry(state.transcripts, sessionId)?.latestInputId ?? null,
          delivery: {
            state: "sending",
            ...(message.delivery.model ? { model: message.delivery.model } : {}),
          },
        }
      : message,
  )
  return resent === state ? state : startingRun(resent, sessionId)
}

function mayBegin(state: WorkspaceState, sessionId: string): boolean {
  return (entry(state.outbox, sessionId) ?? []).some(
    (message) => message.delivery?.state !== "failed",
  )
}

function inputReturned(
  state: WorkspaceState,
  sessionId: string,
  message: TurnMessage | undefined,
  limits: DraftImageLimits,
): WorkspaceState {
  if (!message) return state
  const read = quotedMessageOf(messageText(message))
  const attached = entry(state.composerImages, sessionId) ?? []
  const isLost = isFileLost(message.localImages)
  const own = message.localImages ?? []
  const returned =
    isLost || attached.length === 0
      ? own
      : own
          .filter(({ id }) => message.quotePictures?.includes(id))
          .reduce<readonly DraftImage[]>(
            (kept, image) =>
              draftImagesRefusal([...attached, ...kept], [image], limits)
                ? kept
                : [...kept, image],
            [],
          )
  const images = returned.length > 0 ? [...returned, ...attached] : undefined
  const passages = read?.passages
  if (!images?.length && !passages?.length) return state
  const typed = entry(state.composerText, sessionId)?.text ?? ""
  const words = read ? read.text : messageText(message)
  const isEmpty = typed.trim() === ""
  const withWords =
    words !== "" && (isEmpty || isLost)
      ? composerTextChanged(state, {
          sessionId,
          text: isEmpty ? words : `${words}\n${typed}`,
        })
      : state
  return {
    ...withWords,
    composerImages: images?.length
      ? { ...withWords.composerImages, [sessionId]: images }
      : withWords.composerImages,
    composerQuotes: passages?.length
      ? {
          ...withWords.composerQuotes,
          [sessionId]: [
            ...returnedQuotes(message, passages),
            ...(entry(withWords.composerQuotes, sessionId) ?? []),
          ],
        }
      : withWords.composerQuotes,
  }
}

function returnedQuotes(
  { id, quotePictures }: TurnMessage,
  passages: readonly QuotedPassage[],
): readonly QuotedSelection[] {
  return passages.map((passage, index) => {
    const pictureId = quotePictures?.[index]
    return {
      id: `${id}:quote:${index}`,
      ...passage,
      ...(pictureId ? { pictureId } : {}),
    }
  })
}

function sameIds(
  live: readonly { readonly id: string }[],
  chosen: readonly string[] | undefined,
): boolean {
  return (
    chosen === undefined ||
    (live.length === chosen.length && chosen.every((id, index) => live[index].id === id))
  )
}

export function unsentDiscarded(
  state: WorkspaceState,
  { sessionId, messageId }: { sessionId: string; messageId: string },
  limits: DraftImageLimits,
): WorkspaceState {
  const letGo = entry(state.outbox, sessionId)?.find(
    (message) =>
      message.id === messageId &&
      (message.delivery?.state === "failed" || message.delivery?.state === "waiting"),
  )
  if (!letGo) return state
  const discarded = inputReturned(
    withSent(state, sessionId, messageId, () => null),
    sessionId,
    letGo,
    limits,
  )
  const session = sessionOf(discarded, sessionId)
  if (
    discarded === state ||
    !session ||
    knownToSource(session) ||
    entry(discarded.outbox, sessionId)
  )
    return discarded
  const hasSeparateInput =
    Object.hasOwn(state.composerText, sessionId) ||
    Object.hasOwn(state.composerImages, sessionId) ||
    Object.hasOwn(state.composerQuotes, sessionId) ||
    isSpeaking(state, sessionId)
  const model = entry(discarded.chosenModels, sessionId)
  const fallback = draftHome(discarded, {})
  const home =
    hasSeparateInput || channelOf(discarded, session.channelId)
      ? model
        ? { channelId: session.channelId, model }
        : { channelId: session.channelId }
      : fallback &&
          parseQualifiedId(fallback.channelId).gatewayId ===
            parseQualifiedId(sessionId).gatewayId
        ? fallback
        : undefined
  const access = entry(discarded.accessChoices, sessionId)
  const base = entry(discarded.baseChoices, sessionId)
  const unlisted = forgetSession(discarded, sessionId)
  if (!home) {
    const panes = unlisted.panes
    const showing = panes && paneShowingSession(panes, sessionId)
    if (!panes || !showing) return unlisted
    return withPanes(
      unlisted,
      paneCount(panes) > 1 ? removePane(panes, showing.key) : null,
    )
  }
  const stillShown = discarded.panes && paneShowingSession(discarded.panes, sessionId)
  return stillShown || hasSeparateInput
    ? {
        ...forgetSessionKeepingInput(discarded, sessionId),
        drafts: {
          ...unlisted.drafts,
          [sessionId]: {
            id: sessionId,
            ...home,
            ...(letGo.artifact ? { about: letGo.artifact } : {}),
          },
        },
        accessChoices:
          access?.state === "chosen"
            ? { ...unlisted.accessChoices, [sessionId]: access }
            : unlisted.accessChoices,
        baseChoices: base
          ? { ...unlisted.baseChoices, [sessionId]: base }
          : unlisted.baseChoices,
      }
    : unlisted
}

export function chooseModel(
  state: WorkspaceState,
  { sessionId, model }: { sessionId: string; model: ModelRef },
): WorkspaceState {
  const draft = draftOf(state, sessionId)
  if (draft)
    return { ...state, drafts: { ...state.drafts, [sessionId]: { ...draft, model } } }
  const session = sessionOf(state, sessionId)
  if (!session || !knownToSource(session)) return state
  const choice = entry(state.modelChoices, sessionId)
  const settled = choice?.state === "refused" || choice?.state === "superseded"
  return {
    ...state,
    stagedModels: { ...state.stagedModels, [sessionId]: { ...model } },
    modelChoices: settled ? without(state.modelChoices, sessionId) : state.modelChoices,
  }
}

export function stagedModelSettled(
  state: WorkspaceState,
  { sessionId, model }: { sessionId: string; model: ModelRef },
): WorkspaceState {
  const staged = entry(state.stagedModels, sessionId)
  return staged && sameModel(staged, model)
    ? { ...state, stagedModels: without(state.stagedModels, sessionId) }
    : state
}

export function approvalAnswering(
  state: WorkspaceState,
  {
    sessionId,
    approvalId,
    token,
  }: { sessionId: string; approvalId: string; token: string },
): WorkspaceState {
  const others = (entry(state.answers, sessionId) ?? []).filter(
    (answer) => answer.approvalId !== approvalId,
  )
  return {
    ...state,
    answers: { ...state.answers, [sessionId]: [...others, { approvalId, token }] },
  }
}

export function approvalFailed(
  state: WorkspaceState,
  {
    sessionId,
    approvalId,
    token,
    reason,
  }: {
    sessionId: string
    approvalId: string
    token: string
    reason: WorkspaceFailureReason
  },
): WorkspaceState {
  const answers = entry(state.answers, sessionId) ?? []
  const given = answers.find((answer) => answer.approvalId === approvalId)
  if (!given || given.token !== token) return state
  return {
    ...state,
    answers: {
      ...state.answers,
      [sessionId]: answers.map((answer) =>
        answer === given ? { ...given, failure: reason } : answer,
      ),
    },
  }
}

export function sessionRead(
  state: WorkspaceState,
  { sessionId }: { sessionId: string },
): WorkspaceState {
  const session = sessionOf(state, sessionId)
  return session?.unread ? withSession(state, { ...session, unread: false }) : state
}

export function composerDraftKept(
  state: WorkspaceState,
  { sessionId, revision }: { sessionId: string; revision: number },
): WorkspaceState {
  if (entry(state.composerText, sessionId)?.revision !== revision) return state
  return { ...state, composerText: without(state.composerText, sessionId) }
}

export function composerTextChanged(
  state: WorkspaceState,
  { sessionId, text }: { sessionId: string; text: string },
): WorkspaceState {
  if (!draftOf(state, sessionId) && !sessionOf(state, sessionId)) return state
  if ((entry(state.composerText, sessionId)?.text ?? "") === text) return state
  const composerSpeech = isSpeaking(state, sessionId)
    ? state.composerSpeech
    : without(state.composerSpeech, sessionId)
  if (text === "")
    return {
      ...state,
      composerSpeech,
      composerText: without(state.composerText, sessionId),
    }
  const revision = state.composerRevision + 1
  return {
    ...state,
    composerSpeech,
    composerRevision: revision,
    composerText: { ...state.composerText, [sessionId]: { text, revision } },
  }
}

export function composerImagesAdded(
  state: WorkspaceState,
  { sessionId, images }: { sessionId: string; images: readonly DraftImage[] },
): WorkspaceState {
  if (!draftOf(state, sessionId) && !sessionOf(state, sessionId)) return state
  const held = entry(state.composerImages, sessionId) ?? []
  if (images.length === 0) return state
  return {
    ...state,
    composerImages: { ...state.composerImages, [sessionId]: [...held, ...images] },
  }
}

export function composerImageRemoved(
  state: WorkspaceState,
  { sessionId, imageId }: { sessionId: string; imageId: string },
): WorkspaceState {
  const held = entry(state.composerImages, sessionId)
  if (!held?.some((image) => image.id === imageId)) return state
  const rest = held.filter((image) => image.id !== imageId)
  return {
    ...state,
    composerImages: rest.length
      ? { ...state.composerImages, [sessionId]: rest }
      : without(state.composerImages, sessionId),
  }
}

export function composerQuoteAdded(
  state: WorkspaceState,
  { sessionId, quote }: { sessionId: string; quote: QuotedSelection },
): WorkspaceState {
  if (!draftOf(state, sessionId) && !sessionOf(state, sessionId)) return state
  const held = entry(state.composerQuotes, sessionId) ?? []
  if (composerQuoteRefusal(state, sessionId, quote) !== null) return state
  if (held.some((kept) => kept.id === quote.id)) return state
  return {
    ...state,
    composerQuotes: { ...state.composerQuotes, [sessionId]: [...held, quote] },
  }
}

export function composerQuoteRefusal(
  state: WorkspaceState,
  sessionId: string,
  offered: QuotedPassage | null,
): QuotedSelectionRefusal | null {
  return quotedSelectionRefusal(entry(state.composerQuotes, sessionId) ?? [], offered)
}

export function composerQuoteEdited(
  state: WorkspaceState,
  {
    sessionId,
    quoteId,
    comment,
  }: { sessionId: string; quoteId: string; comment: string },
): WorkspaceState {
  const held = entry(state.composerQuotes, sessionId)
  const kept = held?.find((quote) => quote.id === quoteId)
  const next = held ? quotedComment(held, quoteId, comment) : comment
  if (!held || !kept || kept.comment === next) return state
  return {
    ...state,
    composerQuotes: {
      ...state.composerQuotes,
      [sessionId]: held.map((quote) =>
        quote.id === quoteId ? { ...quote, comment: next } : quote,
      ),
    },
  }
}

export function composerQuoteRemoved(
  state: WorkspaceState,
  { sessionId, quoteId }: { sessionId: string; quoteId: string },
): WorkspaceState {
  const held = entry(state.composerQuotes, sessionId)
  const removed = held?.find((quote) => quote.id === quoteId)
  if (!held || !removed) return state
  const rest = held.filter((quote) => quote !== removed)
  return {
    ...(removed.pictureId === undefined
      ? state
      : composerImageRemoved(state, { sessionId, imageId: removed.pictureId })),
    composerQuotes: rest.length
      ? { ...state.composerQuotes, [sessionId]: rest }
      : without(state.composerQuotes, sessionId),
  }
}
