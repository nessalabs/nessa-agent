import { sameSelection, type ModelSelection } from "../../../chat-core"
import {
  contentText,
  conversationSelectionOpen,
  textContent,
  type ApprovalMode,
  type ConversationSelection,
  type MessageContent,
} from "../../model"
import {
  canTakeBack,
  pickPassedOn,
  runsOn,
  switchingTurn,
  waitingTurns,
} from "../../model/model-pick"
import { findConversation, replaceConversation } from "../internal"
import type { LocalTabs } from "../local-tabs"

export function chooseModel(
  tabs: LocalTabs,
  selection: ConversationSelection,
): LocalTabs {
  const active = findConversation(tabs, tabs.activeId)
  if (!active) return tabs
  if (conversationSelectionOpen(active))
    return replaceConversation(tabs, { ...active, selection })
  const picked = { agent: selection.agent, modelId: selection.model }
  const on = runsOn(active)
  const isSettled =
    on !== undefined &&
    sameSelection(on, picked) &&
    active.modelAsked === undefined &&
    waitingTurns(active).length === 0
  return replaceConversation(tabs, {
    ...active,
    stagedModel: isSettled ? undefined : picked,
  })
}

export function settleModel(
  tabs: LocalTabs,
  id: string,
  confirmed: { selection: ModelSelection; approvalMode?: ApprovalMode },
): LocalTabs {
  const chat = findConversation(tabs, id)
  if (!chat) return tabs
  const { selection, approvalMode } = confirmed
  const { stagedModel } = chat
  return replaceConversation(tabs, {
    ...chat,
    stagedModel:
      stagedModel && sameSelection(stagedModel, selection) ? undefined : stagedModel,
    selection: {
      agent: selection.agent,
      model: selection.modelId,
      approvalMode: approvalMode ?? "ask",
    },
  })
}

export const joinContent = (
  before: MessageContent,
  after: MessageContent,
): MessageContent =>
  contentText(before) === "" || contentText(after) === ""
    ? [...before, ...after]
    : [...before, ...textContent("\n\n"), ...after]

export function takeBackWaiting(tabs: LocalTabs, id: string, turnId: string): LocalTabs {
  const chat = findConversation(tabs, id)
  if (!chat) return tabs
  const taken = waitingTurns(chat).find((turn) => turn.id === turnId)
  if (!taken || taken === switchingTurn(chat) || !canTakeBack(taken)) return tabs
  return replaceConversation(tabs, {
    ...chat,
    draft: joinContent(taken.content, chat.draft),
    draftReset: (chat.draftReset ?? 0) + 1,
    turns: pickPassedOn(chat.turns, taken).filter((turn) => turn !== taken),
  })
}
