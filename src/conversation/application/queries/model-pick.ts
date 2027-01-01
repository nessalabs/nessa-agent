import { sameSelection } from "../../../chat-core"
import type { Conversation } from "../../model"
import { waitingTurns, type TurnModel } from "../../model/model-pick"
import { heldAccessDue } from "./access-pick"
import { keepsWorking } from "./keeps-working"

function takesModelChange(item: Conversation): boolean {
  if (
    item.serverConversationId === undefined ||
    item.controlPending === true ||
    item.readError !== undefined ||
    keepsWorking(item) ||
    (item.modelBusyAt !== undefined && item.modelBusyAt === item.revision)
  )
    return false
  const { remote } = item
  if (!remote) return item.serverReady !== true
  return (
    remote.approvalModeChange === undefined &&
    remote.modelChange?.status !== "changing" &&
    !heldAccessDue(item)
  )
}

export const waitingMessageDue = (item: Conversation): boolean =>
  waitingTurns(item).length > 0 && takesModelChange(item)

export function modelForSend(
  item: Conversation,
  send: {
    readonly press?: unknown
    readonly answersAsk?: string | undefined
    readonly neverWaits?: boolean | undefined
  },
): TurnModel | undefined {
  if (send.press !== undefined || send.answersAsk !== undefined) return undefined
  const last = waitingTurns(item).at(-1)?.model?.selection
  if (send.neverWaits && (last || !takesModelChange(item))) return undefined
  const { stagedModel } = item
  if (stagedModel && !(last && sameSelection(last, stagedModel)))
    return { selection: stagedModel, isPick: true }
  return last && { selection: last }
}
