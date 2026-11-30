import {
  closeView,
  setViewSideChat,
  setViewSidebarHidden,
} from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectChatView, selectSession } from "../../adapters/store/selectors"
import { Conversation } from "../panes/conversation"
import { ChangesView } from "./changes-view"
import { ChatDecisions } from "./chat-decisions"
import { ChatOutputs } from "./chat-outputs"
import type { ViewFrame } from "./view-frame"
import "./chat-views.css"

const ignoreHeading = () => {}

export function ChatViews() {
  const view = useWorkspaceSelector(selectChatView)
  const title = useWorkspaceSelector((state) =>
    view ? selectSession(state, view.sessionId)?.title : undefined,
  )
  const dispatch = useWorkspaceDispatch()
  if (!view) return null
  const frame: ViewFrame = {
    onClose: () => dispatch(closeView()),
    sidebarHidden: view.sidebarHidden,
    onSidebarHiddenChange: (hidden) => dispatch(setViewSidebarHidden({ hidden })),
    sideChat: {
      label: title ?? "Chat",
      shown: view.sideChat,
      onShownChange: (shown) => dispatch(setViewSideChat({ shown })),
      content: view.sideChat ? (
        <div className="chat-views-side-chat" data-chat-views-side={view.sessionId}>
          <Conversation sessionId={view.sessionId} onHeadingVisible={ignoreHeading} />
        </div>
      ) : null,
    },
  }
  switch (view.kind) {
    case "decisions":
      return <ChatDecisions sessionId={view.sessionId} askId={view.askId} frame={frame} />
    case "outputs":
      return <ChatOutputs sessionId={view.sessionId} tabs={view.tabs} frame={frame} />
    case "changes":
      return <ChangesView view={view} frame={frame} />
  }
}
