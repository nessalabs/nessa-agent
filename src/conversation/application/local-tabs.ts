import { emptyTabs, type ConversationTabs } from "../model"

export type LocalTabs = ConversationTabs & {
  nextConversationId: number
  nextTurnId: number
  nextPlacementId: number
}

export function emptyLocalTabs(): LocalTabs {
  return {
    ...emptyTabs(),
    nextConversationId: 1,
    nextTurnId: 1,
    nextPlacementId: 1,
  }
}
