import { answerAsk, followOwnerAsks, waitsOnPerson } from "../../conversation"
import { canUseGateway } from "../../session"
import type { AppStore } from "../../store"
import type { AnswerSent, ScreenCardPorts } from "../application/screen-card"
import type { CardAsk } from "../model/card"

export function cardAsks(store: AppStore) {
  const isConnected = () => canUseGateway(store.getState().session)
  let chats = new Map<string, string>()

  return {
    follow(told: (asks: readonly CardAsk[]) => void): () => void {
      let unfollow: (() => void) | null = null
      const connect = () => {
        if (!isConnected()) {
          unfollow?.()
          unfollow = null
        } else
          unfollow ??= store.dispatch(
            followOwnerAsks((waiting) => {
              const fit = waiting.filter(
                (each) =>
                  waitsOnPerson(each) &&
                  each.ask.access === undefined &&
                  each.ask.choices.every(({ picks }) => picks === undefined),
              )
              chats = new Map(
                fit.map(({ ask, serverConversationId }) => [
                  ask.askId,
                  serverConversationId,
                ]),
              )
              told(
                fit.map(({ ask: { askId, question, choices } }) => ({
                  askId,
                  question,
                  choices: choices.map(({ label, consequence }) => ({
                    label,
                    means: consequence,
                  })),
                })),
              )
            }),
          )
      }
      connect()
      const unsubscribe = store.subscribe(connect)
      return () => {
        unsubscribe()
        unfollow?.()
      }
    },
    async answer({
      askId,
      label,
      turn,
      screen,
    }: Parameters<ScreenCardPorts["answer"]>[0]): Promise<AnswerSent> {
      const serverId = chats.get(askId)
      if (serverId === undefined) return "refused"
      return store
        .dispatch(
          answerAsk({
            serverId,
            askId,
            label,
            executionId: turn,
            screen,
            connected: isConnected(),
          }),
        )
        .unwrap()
    },
  }
}
