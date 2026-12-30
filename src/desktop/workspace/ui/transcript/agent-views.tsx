import {
  AgentViewCard,
  pressOn,
  pressOnItsWay,
  type AgentView,
} from "../../../../conversation"
import { pressTimer, sendMessage, sendWaits } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectOutbox } from "../../adapters/store/selectors"
import { offers } from "../../model/viewer"
import { useViewer } from "../panes/use-viewer"
import "./agent-views.css"

export function AgentViews({
  sessionId,
  views,
}: {
  sessionId: string
  views: readonly AgentView[]
}) {
  const dispatch = useWorkspaceDispatch()
  const maySend = offers("conversation", useViewer(sessionId)).send
  const waits = useWorkspaceSelector((state) => sendWaits(state.workspace, sessionId))
  const outbox = useWorkspaceSelector((state) => selectOutbox(state, sessionId))
  const sent = outbox.flatMap((message) =>
    message.press && message.delivery?.state !== "failed" ? [message.press] : [],
  )
  return (
    <div className="workspace-agent-views">
      {views.map((view) => (
        <AgentViewCard
          key={view.viewId}
          view={view}
          pressing={pressOnItsWay(view, sent)}
          disabled={waits || !maySend}
          onPress={(action) =>
            void dispatch(
              sendMessage({
                sessionId,
                text: action.answer,
                press: pressOn(view, action.id),
                initiator: "person",
              }),
            )
          }
          onTimer={(press) => dispatch(pressTimer({ sessionId, press }))}
        />
      ))}
    </div>
  )
}
