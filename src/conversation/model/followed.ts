import type { Conversation, Turn } from "./types"

const isTaken = (turn: Turn): boolean =>
  turn.from === "user" &&
  turn.agent === undefined &&
  turn.plugin === undefined &&
  turn.steeringTarget === undefined &&
  turn.mode !== "steering" &&
  (turn.receipt === "accepted" || turn.receipt === "delivered")

export function isFollowedInChat(
  chats: readonly Pick<Conversation, "turns">[],
  turnId: string,
): boolean {
  return chats.some(({ turns }) => {
    const at = turns.findIndex((turn) => turn.turnId === turnId)
    return (
      at !== -1 &&
      turns.slice(at + 1).some((turn) => turn.turnId !== turnId && isTaken(turn))
    )
  })
}
