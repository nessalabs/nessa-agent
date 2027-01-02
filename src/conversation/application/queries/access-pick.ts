import type { Conversation } from "../../model"
import { keepsWorking } from "./keeps-working"

export function takesAccessPick(item: Conversation): boolean {
  return (
    item.serverConversationId !== undefined &&
    item.remote !== undefined &&
    item.remote.approvalModeChange === undefined &&
    item.readError === undefined &&
    item.controlPending !== true
  )
}

export function heldAccessDue(item: Conversation): boolean {
  return item.accessHeld !== undefined && takesAccessPick(item) && !keepsWorking(item)
}
