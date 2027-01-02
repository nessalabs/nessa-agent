import {
  AgentViewCard,
  loadFactCards,
  newestPage,
  pressOn,
  pressOnItsWay,
  useArrival,
  usePressedTurns,
  type AgentView,
} from "../../../../conversation"
import { lazyCode } from "../../../lazy/lazy-code"
import { KeyAskView } from "../../../secrets"
import { pressTimer, sendMessage, sendWaits } from "../../adapters/store/commands"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
  useWorkspaceStore,
} from "../../adapters/store/hooks"
import {
  selectOutbox,
  selectTranscript,
  selectTurnTaken,
} from "../../adapters/store/selectors"
import { viewsShown } from "../../model/transcript"
import { offers } from "../../model/viewer"
import { useViewer } from "../panes/use-viewer"
import { useKeysHere } from "../use-keys-here"
import { ToolsAskHere } from "./tools-ask"
import "./agent-views.css"

lazyCode("Cards with facts", loadFactCards)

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
  const { turnIds, arrived } = usePressedTurns(views)
  useArrival(
    useWorkspaceSelector((state) =>
      turnIds.find((turnId) => selectTurnTaken(state, sessionId, turnId)),
    ),
    arrived,
  )
  const newest = useWorkspaceSelector((state) =>
    newestPage(viewsShown(selectTranscript(state, sessionId)?.messages ?? [])),
  )
  const sent = onTheirWay(outbox)
  const press = (
    view: AgentView,
    actionId: string,
    messageId?: string,
    words?: string,
  ) => {
    const action = view.actions?.find(({ id }) => id === actionId)
    if (action)
      void dispatch(
        sendMessage({
          sessionId,
          messageId,
          text: action.answer,
          press: pressOn(view, action.id, words),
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
        ) : view.tools ? (
          <ToolsAskHere
            key={view.viewId}
            view={{ ...view, tools: view.tools }}
            sessionId={sessionId}
            disabled={!maySend}
          />
        ) : (
          <AgentViewCard
            key={view.viewId}
            view={view}
            sessionId={sessionId}
            opensPage={view.viewId === newest}
            pressing={pressOnItsWay(view, sent)}
            disabled={waits || !maySend}
            editable={maySend}
            onPress={(action, messageId, words) =>
              press(view, action.id, messageId, words)
            }
            onTimer={(timer) => dispatch(pressTimer({ sessionId, press: timer }))}
          />
        ),
      )}
    </div>
  )
}
