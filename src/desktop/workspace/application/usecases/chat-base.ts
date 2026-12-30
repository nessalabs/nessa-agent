import type { BaseChoice } from "../../model/chat-base"
import type { SessionSummary } from "../../model/workspace-index"
import { knownToSource } from "../../model/revision"
import { draftOf, entry, sessionOf, type WorkspaceState } from "../workspace-state"

function newChatHome(state: WorkspaceState, sessionId: string): string | undefined {
  const draft = draftOf(state, sessionId)
  if (draft) return draft.channelId
  const session = sessionOf(state, sessionId)
  return session && !knownToSource(session) ? session.channelId : undefined
}

export function baseChoiceOf(
  state: WorkspaceState,
  sessionId: string,
): BaseChoice | undefined {
  const channelId = newChatHome(state, sessionId)
  if (channelId === undefined) return undefined
  const held = entry(state.baseChoices, sessionId)
  return held?.channelId === channelId ? held : { channelId, state: "open" }
}

export function choicesAtStart(
  state: WorkspaceState,
  sessionId: string,
): WorkspaceState["baseChoices"] {
  const choice = baseChoiceOf(state, sessionId)
  return choice ? { ...state.baseChoices, [sessionId]: choice } : state.baseChoices
}

export function baseIsOpen(state: WorkspaceState, sessionId: string): boolean {
  return (
    baseChoiceOf(state, sessionId)?.state === "open" &&
    (entry(state.outbox, sessionId) ?? []).every(
      (message) => message.delivery?.state === "failed",
    )
  )
}

function withBase(
  state: WorkspaceState,
  sessionId: string,
  choice: BaseChoice,
): WorkspaceState {
  return { ...state, baseChoices: { ...state.baseChoices, [sessionId]: choice } }
}

export function baseChosen(
  state: WorkspaceState,
  { sessionId, from }: { sessionId: string; from?: string },
): WorkspaceState {
  const shown = baseChoiceOf(state, sessionId)
  if (!shown || !baseIsOpen(state, sessionId) || shown.from === from) return state
  const { channelId } = shown
  return withBase(state, sessionId, {
    channelId,
    ...(from === undefined ? {} : { from }),
    state: "open",
  })
}

export function baseAsked(
  state: WorkspaceState,
  { sessionId }: { sessionId: string },
): WorkspaceState {
  const shown = baseChoiceOf(state, sessionId)
  if (shown?.state !== "open") return state
  const { byItself: _earlier, ...choice } = shown
  const isByItself = state.startsByItself && shown.from === undefined
  return withBase(state, sessionId, {
    ...choice,
    ...(isByItself ? { byItself: true } : {}),
    state: "asked",
  })
}

export function startsByItselfSet(
  state: WorkspaceState,
  { byItself }: { byItself: boolean },
): WorkspaceState {
  return state.startsByItself === byItself
    ? state
    : { ...state, startsByItself: byItself }
}

export function baseRefused(
  state: WorkspaceState,
  { sessionId, messageId }: { sessionId: string; messageId: string },
): WorkspaceState {
  const held = entry(state.baseChoices, sessionId)
  const isTheLastOne = (entry(state.outbox, sessionId) ?? []).every(
    ({ id, delivery }) => id === messageId || delivery?.state === "failed",
  )
  return held?.state === "asked" && isTheLastOne
    ? withBase(state, sessionId, { ...held, state: "open" })
    : state
}

export function baseUnsure(
  state: WorkspaceState,
  { sessionId }: { sessionId: string },
): WorkspaceState {
  const held = entry(state.baseChoices, sessionId)
  return held && held.state !== "unsure"
    ? withBase(state, sessionId, { ...held, state: "unsure" })
    : state
}

export function baseFiled(
  choices: WorkspaceState["baseChoices"],
  from: SessionSummary,
  to: SessionSummary,
): WorkspaceState["baseChoices"] {
  const held = entry(choices, from.id)
  return held?.channelId === from.channelId
    ? { ...choices, [from.id]: { ...held, channelId: to.channelId } }
    : choices
}
