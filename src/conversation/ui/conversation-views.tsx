import { useContext } from "react"
import { MiniViewAction } from "@nessa-ui/react/mini-view"
import {
  KEY_NOT_NOW,
  newestPage,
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
import { useArrival, usePressedTurns } from "./message-edits"
import { OpenNessa } from "./open-nessa"

const reached: readonly string[] = ["failed", "delivered"]
const taken: readonly string[] = ["accepted", "queued", "delivered"]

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
  const { turnIds, arrived } = usePressedTurns(views)
  useArrival(
    turnIds.find((turnId) =>
      conversation.turns.some(
        (turn) =>
          turn.from === "user" && turn.turnId === turnId && taken.includes(turn.receipt),
      ),
    ),
    arrived,
  )
  const openNessa = useContext(OpenNessa)
  if (!views?.length) return null
  const sent = conversation.turns.flatMap((turn) =>
    turn.from === "user" && turn.press && !reached.includes(turn.receipt)
      ? [turn.press]
      : [],
  )
  const press = (
    view: AgentView,
    action: AgentViewAction,
    executionId?: string,
    words?: string,
  ) =>
    void dispatch(
      sendDraft({
        id: conversation.id,
        executionId,
        content: textContent(action.answer),
        press: pressOn(view, action.id, words),
        besideDraft: true,
        connected: gatewayAvailable,
      }),
    )
  const newest = newestPage(
    conversation.turns.flatMap((turn) =>
      turn.from === "user" ? [] : (turn.views ?? []),
    ),
  )
  return views.map((view) => {
    const pressing = pressOnItsWay(view, sent)
    const later = view.actions?.find(({ id }) => id === KEY_NOT_NOW)
    return (
      <AgentViewCard
        key={view.viewId}
        view={view}
        sessionId={conversation.serverConversationId}
        opensPage={view.viewId === newest}
        pressing={pressing}
        disabled={!gatewayAvailable}
        giving={
          view.key && openNessa ? (
            <footer className="agent-view-actions">
              {later ? (
                <MiniViewAction
                  emphasis="quiet"
                  disabled={!gatewayAvailable || pressing !== undefined}
                  onClick={() => press(view, later)}
                >
                  {later.label}
                </MiniViewAction>
              ) : null}
              <MiniViewAction emphasis="main" onClick={openNessa}>
                Give it in Nessa
              </MiniViewAction>
            </footer>
          ) : undefined
        }
        onPress={(action, turnId, words) => press(view, action, turnId, words)}
        onTimer={(press) => dispatch(pressTimer(conversation.id, press))}
      />
    )
  })
}
