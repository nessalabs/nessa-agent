import type { ConversationEffects } from "../../application/ports"
import { isScreeningAsk, type OwnerAskView } from "../../model/owner-ask"

export interface WaitingAsk {
  serverConversationId: string
  title: string | null
  ask: OwnerAskView
}

export function waitsOnPerson(waiting: WaitingAsk | undefined): waiting is WaitingAsk {
  return waiting !== undefined && !isScreeningAsk(waiting.ask)
}

export const followOwnerAsks =
  (told: (asks: WaitingAsk[]) => void) =>
  (
    _dispatch: unknown,
    _getState: unknown,
    extra: { conversation: ConversationEffects },
  ): (() => void) =>
    extra.conversation.followList(false, {
      list(list) {
        told(
          list.conversations.flatMap((row) =>
            row.ask
              ? [
                  {
                    serverConversationId: row.sessionId,
                    title: row.title,
                    ask: row.ask,
                  },
                ]
              : [],
          ),
        )
      },
      failed(reason, cause) {
        console.warn("[nessa] asked decisions were not refreshed", reason, cause)
      },
    })
