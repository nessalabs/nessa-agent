import type { Conversation } from "../../model"
import { waitingTurns } from "../../model/model-pick"
import { keepsWorking } from "./keeps-working"

export function followedChats(
  conversations: readonly Conversation[],
  activeId: string,
  behindMost: number,
): readonly string[] {
  const ready = conversations.filter((item) => item.serverReady)
  const shown = ready.filter((item) => item.id === activeId)
  const behind = ready.filter(
    (item) =>
      item.id !== activeId && (keepsWorking(item) || waitingTurns(item).length > 0),
  )
  return [...shown, ...behind.slice(0, behindMost)].map((item) => item.id)
}
