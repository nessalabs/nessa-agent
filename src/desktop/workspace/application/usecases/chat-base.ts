import {
  branchesAnswered,
  branchesAsked,
  branchesMissed,
  type BaseChoice,
  type BranchesRead,
  type ProjectBranches,
} from "../../model/chat-base"
import { parseQualifiedId } from "../../model/gateway-id"
import type { SessionSummary } from "../../model/workspace-index"
import { knownToSource } from "../../model/revision"
import {
  draftOf,
  entry,
  sessionOf,
  startsIn,
  type WorkspaceState,
} from "../workspace-state"

function newChatHome(state: WorkspaceState, sessionId: string): string | undefined {
  const draft = draftOf(state, sessionId)
  if (draft) return draft.channelId
  const session = sessionOf(state, sessionId)
  return session && !knownToSource(session) ? session.channelId : undefined
}

function usualChoice(
  state: WorkspaceState,
  sessionId: string,
  channelId: string,
): BaseChoice {
  const folder: BaseChoice = { channelId, state: "open" }
  if (!state.startsInOwnWorktree) return folder
  const project = startsIn(state, channelId, sessionId)
  if (entry(state.gateways, parseQualifiedId(project).gatewayId)?.isOrganization)
    return folder
  const read = entry(state.branchReads, project)
  if (read?.branches === undefined) return { ...folder, unread: true }
  return read.start === undefined ? folder : { ...folder, from: read.start }
}

export function baseChoiceOf(
  state: WorkspaceState,
  sessionId: string,
): BaseChoice | undefined {
  const channelId = newChatHome(state, sessionId)
  if (channelId === undefined) return undefined
  const held = entry(state.baseChoices, sessionId)
  return held?.channelId === channelId && !held.unread
    ? held
    : usualChoice(state, sessionId, channelId)
}

export function projectToRead(
  state: WorkspaceState,
  sessionId: string,
): string | undefined {
  const choice = baseChoiceOf(state, sessionId)
  return choice?.unread ? startsIn(state, choice.channelId, sessionId) : undefined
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
  if (!shown || !baseIsOpen(state, sessionId)) return state
  const isPicked = shown === entry(state.baseChoices, sessionId)
  if (isPicked && shown.from === from) return state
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
  if (shown?.state !== "open" || shown.unread) return state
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

export function startsInOwnWorktreeSet(
  state: WorkspaceState,
  { own }: { own: boolean },
): WorkspaceState {
  return state.startsInOwnWorktree === own
    ? state
    : { ...state, startsInOwnWorktree: own }
}

function withRead(
  state: WorkspaceState,
  projectId: string,
  read: BranchesRead,
): WorkspaceState {
  return { ...state, branchReads: { ...state.branchReads, [projectId]: read } }
}

export const projectBranchesAsked = (
  state: WorkspaceState,
  { projectId }: { projectId: string },
): WorkspaceState =>
  withRead(state, projectId, branchesAsked(entry(state.branchReads, projectId)))

export function projectBranchesAnswered(
  state: WorkspaceState,
  {
    projectId,
    ask,
    branches,
  }: { projectId: string; ask: number; branches: ProjectBranches | null },
): WorkspaceState {
  const read = entry(state.branchReads, projectId)
  return read ? withRead(state, projectId, branchesAnswered(read, ask, branches)) : state
}

export function projectBranchesMissed(
  state: WorkspaceState,
  { projectId, ask }: { projectId: string; ask: number },
): WorkspaceState {
  const read = entry(state.branchReads, projectId)
  return read ? withRead(state, projectId, branchesMissed(read, ask)) : state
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
