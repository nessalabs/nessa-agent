import type { Conversation } from "../../model"

const ON_ITS_WAY = new Set(["sending", "accepted", "queued"])

export function keepsWorking(item: Conversation): boolean {
  return (
    item.sendsWhenReady === true ||
    item.phase !== "idle" ||
    item.remote?.running === true ||
    (item.remote?.pending.length ?? 0) > 0 ||
    item.turns.some((turn) => turn.from === "user" && ON_ITS_WAY.has(turn.receipt))
  )
}
