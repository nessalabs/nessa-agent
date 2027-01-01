import type { ModelRequest, ModelSelection } from "../../chat-core"
import type { Conversation, UserTurn } from "./types"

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

export const waitingTurns = (chat: Pick<Conversation, "turns">): UserTurn[] =>
  chat.turns.filter(
    (turn): turn is UserTurn => turn.from === "user" && turn.receipt === "waiting",
  )

export function waitingTogether(chat: Pick<Conversation, "turns">): UserTurn[] {
  const waiting = waitingTurns(chat)
  const nextPick = waiting.findIndex((turn, index) => index > 0 && turn.model?.isPick)
  return nextPick < 0 ? waiting : waiting.slice(0, nextPick)
}
