import {
  AgentViewCard,
  pressOn,
  pressOnItsWay,
  type AgentView,
} from "../../../../conversation"
import { KeyAskView } from "../../../secrets"
import { pressTimer, sendMessage, sendWaits } from "../../adapters/store/commands"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
  useWorkspaceStore,
} from "../../adapters/store/hooks"
import { selectOutbox, selectTranscript } from "../../adapters/store/selectors"
import { viewsShown } from "../../model/transcript"
import { offers } from "../../model/viewer"
import { useViewer } from "../panes/use-viewer"
import { useKeysHere } from "../use-keys-here"
import "./agent-views.css"

const onTheirWay = (outbox: ReturnType<typeof selectOutbox>) =>
  outbox.flatMap((message) =>
    message.press && message.delivery?.state !== "failed" ? [message.press] : [],
  )

export function AgentViews({
  sessionId,
  views,
}: {
  sessionId: string
  views: readonly AgentView[]
}) {
  const store = useWorkspaceStore()
  const dispatch = useWorkspaceDispatch()
  const maySend = offers("conversation", useViewer(sessionId)).send
  const keysHere = useKeysHere(sessionId)
  const waits = useWorkspaceSelector((state) => sendWaits(state.workspace, sessionId))
  const outbox = useWorkspaceSelector((state) => selectOutbox(state, sessionId))
  const sent = onTheirWay(outbox)
  const press = (view: AgentView, actionId: string) => {
    const action = view.actions?.find(({ id }) => id === actionId)
    if (action)
      void dispatch(
        sendMessage({
          sessionId,
          text: action.answer,
          press: pressOn(view, action.id),
          initiator: "person",
        }),
      )
  }
  const pressIfUnchanged = (view: AgentView, actionId: string) => {
    const state = store.getState()
    const { messages } = selectTranscript(state, sessionId) ?? {}
    const now = viewsShown(messages ?? []).find(({ viewId }) => viewId === view.viewId)
    if (now?.state !== "open" || now.version !== view.version) return
    if (pressOnItsWay(now, onTheirWay(selectOutbox(state, sessionId)))) return
    press(now, actionId)
  }
  return (
    <div className="workspace-agent-views">
      {views.map((view) =>
        view.key ? (
          <KeyAskView
            key={view.viewId}
            view={{ ...view, key: view.key }}
            sessionId={sessionId}
            isHere={keysHere && maySend}
            disabled={waits || pressOnItsWay(view, sent) !== undefined}
            onAnswer={(actionId) => pressIfUnchanged(view, actionId)}
          />
        ) : (
          <AgentViewCard
            key={view.viewId}
            view={view}
            pressing={pressOnItsWay(view, sent)}
            disabled={waits || !maySend}
            onPress={(action) => press(view, action.id)}
            onTimer={(timer) => dispatch(pressTimer({ sessionId, press: timer }))}
          />
        ),
      )}
    </div>
  )
}
