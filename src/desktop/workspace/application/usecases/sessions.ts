import type { FailureDiagnostic } from "../../model/failure"
/**
 * What the person does to a session — send to it, answer its approval, choose
 * its model, archive it. The source owns sessions and their conversations, so
 * nothing here writes into what the source said: what the person does waits
 * beside it — a sent message in the outbox, an answer in `answers`, a chosen
 * model in `chosenModels` or staged in `stagedModels` — until the source's own replacements settle it
 * (`updates.ts`). The one mark the window clears itself is "unread", since
 * showing a session is reading it. Pinning and archiving are the source's to
 * show; a session the source has not spoken of cannot be either yet.
 */
import {
  sameSelection,
  type ModelChoice,
  type ModelSettlement,
} from "../../model/model-choice"
import type { Initiator } from "../ports"
import type { WorkspaceFailureReason } from "../../model/failure"
import { knownToSource } from "../../model/revision"
import { parseQualifiedId } from "../../model/gateway-id"
import { sameModel, type ModelRef } from "../../model/workspace-index"
import { startSession } from "../../model/session-lifecycle"
import { messageText, type TurnMessage } from "../../model/transcript"
import { imagesLine, type DraftImage } from "../../model/draft-images"
import { paneCount, removePane } from "../../../split-panes/model/pane-layout"
import {
  channelOf,
  draftOf,
  draftModel,
  entry,
  forgetSession,
  paneShowingSession,
  sessionOf,
  without,
  withPanes,
  withSession,
  type ComposerSelection,
  type WorkspaceState,
} from "../workspace-state"
import { draftHome } from "./panes"

/**
 * A session the source has not begun is the window's own: while a message
 * that starts it is on its way, the window shows it running.
 */
function startingRun(state: WorkspaceState, sessionId: string): WorkspaceState {
  const session = sessionOf(state, sessionId)
  return session && !knownToSource(session) && session.status !== "running"
    ? withSession(state, { ...session, status: "running" })
    : state
}

/**
 * The person sent a message. A draft starts with it — titled by it, listed
 * from now as running, at revision 0 until the source speaks of it — keeping
 * its id. The message waits in the outbox, marked as sending, until the
 * source's conversation includes it; what else a session the source has
 * begun shows is the source's to say.
 */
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
  if (
    selection &&
    (initiator !== "person" ||
      message.spoken ||
      liveDraft?.revision !== selection.draft?.revision ||
      liveDraft?.text !== selection.draft?.text ||
      messageText(message) !== (selection.draft?.text.trim() ?? "") ||
      (selection.imageIds &&
        (liveImages.length !== selection.imageIds.length ||
          selection.imageIds.some((id, index) => liveImages[index].id !== id))))
  )
    return state
  const attached = selection?.imageIds ? liveImages : []
  const { localImages: _ignored, ...sent } = message
  // The model chosen in the home is the person's, and stays theirs: no summary
  // the source sends of the new session speaks for it.
  const started =
    draft && startsOn
      ? withSession(
          {
            ...state,
            drafts: without(state.drafts, sessionId),
            chosenModels: draft.model
              ? { ...state.chosenModels, [sessionId]: draft.model }
              : state.chosenModels,
          },
          startSession(
            draft,
            startsOn,
            messageText(message) || imagesLine(attached),
            message.at,
          ),
        )
      : startingRun(state, sessionId)
  return {
    ...started,
    composerText: selection?.draft
      ? without(started.composerText, sessionId)
      : started.composerText,
    // The composer's images go only with a message that took them.
    composerImages: attached.length
      ? without(started.composerImages, sessionId)
      : started.composerImages,
    outbox: {
      ...started.outbox,
      [sessionId]: [
        ...outbox,
        {
          ...sent,
          ...(attached.length ? { localImages: attached } : {}),
          observedInput: entry(state.transcripts, sessionId)?.latestInputId ?? null,
        },
      ],
    },
  }
}

/** Changes one message in a session's outbox; the same state when nothing changes. */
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

/** The source took the message; it is no longer marked as sending. */
export function messageDelivered(
  state: WorkspaceState,
  { sessionId, messageId }: { sessionId: string; messageId: string },
): WorkspaceState {
  return withSent(state, sessionId, messageId, (message) => {
    if (message.delivery?.state !== "sending") return message
    const { delivery: _delivered, ...delivered } = message
    return delivered
  })
}

/**
 * The source did not take the message: it stays, saying why. A session the
 * source has not begun is at rest once no message that could begin it is
 * left — none on its way, none taken; any other stands as the source last
 * said.
 */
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

/** A refused message is sent again, in its place and under its id. */
export function messageResent(
  state: WorkspaceState,
  { sessionId, messageId }: { sessionId: string; messageId: string },
): WorkspaceState {
  const resent = withSent(state, sessionId, messageId, (message) =>
    message.delivery?.state === "failed" || message.delivery?.state === "waiting"
      ? {
          ...message,
          ...(message.delivery.state === "failed" &&
          message.selectionIntent &&
          !message.delivery.selectionApplied
            ? { selectionIntent: "retry" as const }
            : {}),
          observedInput: entry(state.transcripts, sessionId)?.latestInputId ?? null,
          delivery: { state: "sending" },
        }
      : message,
  )
  return resent === state ? state : startingRun(resent, sessionId)
}

/**
 * Whether a message in the session's outbox may yet begin it at the source:
 * one on its way, or one the source took and has not yet shown.
 */
function mayBegin(state: WorkspaceState, sessionId: string): boolean {
  return (entry(state.outbox, sessionId) ?? []).some(
    (message) => message.delivery?.state !== "failed",
  )
}

/**
 * Images on a refused message the person let go come back to the composer,
 * with its words when nothing is typed there: they were pasted, and nothing
 * else holds them. A composer already holding images keeps its own.
 */
function imagesReturned(
  state: WorkspaceState,
  sessionId: string,
  message: TurnMessage | undefined,
): WorkspaceState {
  const images = message?.localImages
  if (!message || !images?.length || entry(state.composerImages, sessionId)?.length)
    return state
  const typed = entry(state.composerText, sessionId)?.text ?? ""
  const words = messageText(message)
  return {
    ...(typed.trim() === "" && words !== ""
      ? composerTextChanged(state, { sessionId, text: words })
      : state),
    composerImages: { ...state.composerImages, [sessionId]: images },
  }
}

/**
 * The person let a message the source refused go. A session the source never
 * began, left with nothing to begin it, was never a session: its pane goes
 * back to a new session's home under the same id — in its channel while that
 * is still listed — and it leaves the lists. With no home to go back to, its
 * pane closes.
 */
export function unsentDiscarded(
  state: WorkspaceState,
  { sessionId, messageId }: { sessionId: string; messageId: string },
): WorkspaceState {
  const letGo = entry(state.outbox, sessionId)?.find(
    (message) =>
      message.id === messageId &&
      (message.delivery?.state === "failed" || message.delivery?.state === "waiting"),
  )
  if (!letGo) return state
  const discarded = imagesReturned(
    withSent(state, sessionId, messageId, () => null),
    sessionId,
    letGo,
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
    Object.hasOwn(state.composerImages, sessionId)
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
  // The access chosen for it goes back with the home, as its model does.
  const access = entry(discarded.accessChoices, sessionId)
  const text = entry(discarded.composerText, sessionId)?.text
  const images = entry(discarded.composerImages, sessionId)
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
    ? composerTextChanged(
        {
          ...unlisted,
          drafts: {
            ...unlisted.drafts,
            [sessionId]: { id: sessionId, ...home },
          },
          composerImages:
            images === undefined
              ? unlisted.composerImages
              : { ...unlisted.composerImages, [sessionId]: images },
          accessChoices:
            access?.state === "chosen"
              ? { ...unlisted.accessChoices, [sessionId]: access }
              : unlisted.accessChoices,
        },
        { sessionId, text: text ?? "" },
      )
    : unlisted
}

/**
 * A model picked in a session's composer. A draft starts on it. An
 * established session only stages it: nothing is asked of the source until
 * the next message is sent (`model-commands.ts`). Picking the model the
 * session runs takes a switch back, since that send then asks nothing.
 * Never overrides the summary.
 */
export function chooseModel(
  state: WorkspaceState,
  { sessionId, model }: { sessionId: string; model: ModelRef },
): WorkspaceState {
  const draft = draftOf(state, sessionId)
  if (draft)
    return { ...state, drafts: { ...state.drafts, [sessionId]: { ...draft, model } } }
  const session = sessionOf(state, sessionId)
  if (!session || !knownToSource(session)) return state
  // A new pick is the person's newer word: an earlier one the source refused
  // is no longer said. One not known to be settled stays, so the next send
  // still checks it (`modelUnsettled`).
  const choice = entry(state.modelChoices, sessionId)
  const settled = choice?.state === "refused" || choice?.state === "superseded"
  // Even the model the summary shows stays staged: that model may still be
  // moving (a change of this window's or another client's can land late), so
  // only the send decides. A send whose pick the chat settled on asks nothing.
  return {
    ...state,
    stagedModels: { ...state.stagedModels, [sessionId]: { ...model } },
    modelChoices: settled ? without(state.modelChoices, sessionId) : state.modelChoices,
  }
}

/**
 * A staged pick the source made or refused outright: no longer waiting for
 * a send. Only that pick; a newer one made meanwhile still waits.
 */
export function stagedModelSettled(
  state: WorkspaceState,
  { sessionId, model }: { sessionId: string; model: ModelRef },
): WorkspaceState {
  const staged = entry(state.stagedModels, sessionId)
  return staged && sameModel(staged, model)
    ? { ...state, stagedModels: without(state.stagedModels, sessionId) }
    : state
}

/** An answer to an approval is on its way; it cannot be given twice meanwhile. */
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

/**
 * The source did not confirm the answer: the approval asks again, saying why.
 * An answer that did reach the agent answers "already answered" if given
 * again, until the source's next conversation lets the approval go.
 */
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
  // An earlier answer's refusal, arriving late, says nothing of the one on its way now.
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

/**
 * The person has seen the session: its unread mark clears here at once, and
 * the source is told (`adapters/store/effects.ts`). An update that marks it
 * unread again while it is shown is read in turn.
 */
export function sessionRead(
  state: WorkspaceState,
  { sessionId }: { sessionId: string },
): WorkspaceState {
  const session = sessionOf(state, sessionId)
  return session?.unread ? withSession(state, { ...session, unread: false }) : state
}

/**
 * A comment the composer held went through: its text leaves the field only
 * when the field still holds the revision that was sent, so what the person
 * typed while it was on its way stays.
 */
export function composerDraftKept(
  state: WorkspaceState,
  { sessionId, revision }: { sessionId: string; revision: number },
): WorkspaceState {
  if (entry(state.composerText, sessionId)?.revision !== revision) return state
  return { ...state, composerText: without(state.composerText, sessionId) }
}

/**
 * What is typed in a session's composer and not sent — by the person, or an
 * agent writing it for them. The window's own, kept beside the session so it
 * outlives a change of layout or a pane showing something else; empty, it
 * is not kept. A session or new session the window does not hold keeps none.
 */
export function composerTextChanged(
  state: WorkspaceState,
  { sessionId, text }: { sessionId: string; text: string },
): WorkspaceState {
  if (!draftOf(state, sessionId) && !sessionOf(state, sessionId)) return state
  if (text === "") {
    const composerText = without(state.composerText, sessionId)
    return composerText === state.composerText ? state : { ...state, composerText }
  }
  if (entry(state.composerText, sessionId)?.text === text) return state
  const revision = state.composerRevision + 1
  return {
    ...state,
    composerRevision: revision,
    composerText: { ...state.composerText, [sessionId]: { text, revision } },
  }
}

/**
 * Images put on a session's next message, after those already there, once
 * the command that offers them has held them to a message's bounds
 * (`addComposerImages`). A session or new session the window does not hold
 * keeps none.
 */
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

/** One image taken off a session's next message; none left, nothing is kept. */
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
