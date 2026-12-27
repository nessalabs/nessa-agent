import {
  handoverOf,
  wishFor,
  type Handover,
  type HandoverAsks,
} from "../../model/handover"
import {
  type HandoverAnswer,
  type HandoverDesk,
  type HandoverDialog,
  type WorkspaceState,
} from "../workspace-state"

function onDesk(state: WorkspaceState, change: Partial<HandoverDesk>): WorkspaceState {
  return { ...state, handover: { ...state.handover, ...change } }
}

function kept<T>(
  record: Readonly<Record<string, T>>,
  keeps: (id: string) => boolean,
): Readonly<Record<string, T>> {
  return Object.fromEntries(Object.entries(record).filter(([id]) => keeps(id)))
}

function put<T>(
  record: Readonly<Record<string, T>>,
  id: string,
  value: T | null,
): Readonly<Record<string, T>> {
  const others = kept(record, (each) => each !== id)
  return value === null ? others : { ...others, [id]: value }
}

export function handoversHeard(
  state: WorkspaceState,
  heard: readonly Handover[],
): WorkspaceState {
  const { chats: before, said } = state.handover
  const chats = Object.fromEntries(heard.map((each) => [each.sessionId, each]))
  const isSame = (id: string) =>
    handoverOf(chats, id)?.stage === handoverOf(before, id)?.stage
  const { dialog } = state.handover
  const asked = dialog?.asks === "take-back" && handoverOf(chats, dialog.sessionId)
  const isOver =
    dialog?.asks === "take-back" && (!asked || wishFor(asked) !== "take_back")
  return onDesk(state, {
    chats,
    said: kept(said, isSame),
    dialog: isOver ? null : dialog,
  })
}

export function asksHeard(state: WorkspaceState, asks: HandoverAsks): WorkspaceState {
  const waiting = new Set(asks.items.map(({ invitationId }) => invitationId))
  const { answers } = state.handover
  return onDesk(state, {
    asks,
    answers: kept(answers, (id) => waiting.has(id) || answers[id].isWaiting),
  })
}

export function handoverSaid(
  state: WorkspaceState,
  { sessionId, said }: { sessionId: string; said: string | null },
): WorkspaceState {
  return onDesk(state, { said: put(state.handover.said, sessionId, said) })
}

export function handoverAnswered(
  state: WorkspaceState,
  { invitationId, answer }: { invitationId: string; answer: HandoverAnswer | null },
): WorkspaceState {
  return onDesk(state, { answers: put(state.handover.answers, invitationId, answer) })
}

export function dialogShown(
  state: WorkspaceState,
  dialog: HandoverDialog | null,
): WorkspaceState {
  return onDesk(state, { dialog })
}
