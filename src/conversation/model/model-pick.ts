import { sameSelection, type ModelRequest, type ModelSelection } from "../../chat-core"
import type { Conversation, Turn, UserTurn } from "./types"

export interface TurnModel {
  readonly selection: ModelSelection
  readonly isPick?: true
}

export interface ModelAsked {
  readonly request: ModelRequest
  readonly state: "asking" | "unknown"
}

export function runsOn(
  chat: Pick<Conversation, "remote" | "selection">,
): ModelSelection | undefined {
  const { remote, selection } = chat
  const on = remote ?? selection
  return on && { agent: on.agent, modelId: on.model }
}

export const shownModel = (
  chat: Pick<Conversation, "remote" | "selection" | "stagedModel">,
): ModelSelection | undefined => chat.stagedModel ?? runsOn(chat)

export function pendingSwitch(
  chat: Pick<
    Conversation,
    "remote" | "selection" | "stagedModel" | "modelAsked" | "serverConversationId"
  >,
): { from: ModelSelection; to: ModelSelection } | undefined {
  const from = runsOn(chat)
  const to = chat.stagedModel
  if (!chat.serverConversationId || !from || !to || sameSelection(from, to)) return
  return chat.modelAsked?.state === "asking" ? undefined : { from, to }
}

export const waitingTurns = (chat: Pick<Conversation, "turns">): UserTurn[] =>
  chat.turns.filter(
    (turn): turn is UserTurn => turn.from === "user" && turn.receipt === "waiting",
  )

export const switchingTurn = (
  chat: Pick<Conversation, "turns" | "modelAsked">,
): UserTurn | undefined =>
  chat.modelAsked?.state === "asking" ? waitingTurns(chat)[0] : undefined

export function waitingTogether(chat: Pick<Conversation, "turns">): UserTurn[] {
  const waiting = waitingTurns(chat)
  const nextPick = waiting.findIndex((turn, index) => index > 0 && turn.model?.isPick)
  return nextPick < 0 ? waiting : waiting.slice(0, nextPick)
}

export function takesImages(
  chat: Pick<Conversation, "turns" | "remote" | "stagedModel">,
): boolean | undefined {
  const next = chat.stagedModel ?? waitingTurns(chat).at(-1)?.model?.selection
  if (chat.remote && next && next.agent !== chat.remote.agent) return true
  return chat.remote?.capabilities.imageInput
}

export const canTakeBack = (turn: UserTurn): boolean =>
  turn.receipt === "waiting" &&
  turn.content.every((part) => part.type !== "image-reference")

export function pickPassedOn(turns: readonly Turn[], leaving: UserTurn): Turn[] {
  const waiting = waitingTurns({ turns: [...turns] })
  const place = waiting.indexOf(leaving)
  const heir = place >= 0 && leaving.model?.isPick ? waiting[place + 1] : undefined
  return turns.map((turn) =>
    turn === heir && heir.model
      ? { ...heir, model: { ...heir.model, isPick: true } }
      : turn,
  )
}
