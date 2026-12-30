import {
  pressOn,
  pressOnItsWay,
  textContent,
  type AgentView,
  type AgentViewAction,
  type Conversation,
} from "../model"
import { useConversationDispatch } from "../adapters/store/hooks"
import { sendDraft } from "../adapters/store/slice"
import { pressTimer } from "../adapters/store/view-timer"
import { AgentViewCard } from "./agent-view"

const reached: readonly string[] = ["failed", "delivered"]

export function ConversationViews({
  conversation,
  views,
  gatewayAvailable,
}: {
  conversation: Conversation
  views: readonly AgentView[] | undefined
  gatewayAvailable: boolean
}) {
  const dispatch = useConversationDispatch()
  if (!views?.length) return null
  const sent = conversation.turns.flatMap((turn) =>
    turn.from === "user" && turn.press && !reached.includes(turn.receipt)
      ? [turn.press]
      : [],
  )
  const press = (view: AgentView, action: AgentViewAction) =>
    void dispatch(
      sendDraft({
        id: conversation.id,
        content: textContent(action.answer),
        press: pressOn(view, action.id),
        besideDraft: true,
        connected: gatewayAvailable,
      }),
    )
  return views.map((view) => (
    <AgentViewCard
      key={view.viewId}
      view={view}
      pressing={pressOnItsWay(view, sent)}
      disabled={!gatewayAvailable}
      onPress={(action) => press(view, action)}
      onTimer={(press) => dispatch(pressTimer(conversation.id, press))}
    />
  ))
}
