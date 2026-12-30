import { isFollowedInChat, sendReply } from "../../conversation"
import { canUseGateway } from "../../session"
import type { AppStore } from "../../store"
import type { AnswerSent, ScreenCard, ScreenCardPorts } from "../application/screen-card"

export function cardReplies(store: AppStore) {
  return {
    follow: (card: Pick<ScreenCard, "replying" | "spoken">): (() => void) =>
      store.subscribe(() => {
        const turn = card.replying()
        const { conversations } = store.getState().conversation
        if (turn !== null && isFollowedInChat(conversations, turn)) card.spoken(turn)
      }),
    send: ({
      chat,
      text,
      turn,
      screen,
    }: Parameters<ScreenCardPorts["reply"]>[0]): Promise<AnswerSent> =>
      store
        .dispatch(
          sendReply({
            serverId: chat,
            text,
            executionId: turn,
            screen,
            connected: canUseGateway(store.getState().session),
          }),
        )
        .unwrap(),
  }
}
