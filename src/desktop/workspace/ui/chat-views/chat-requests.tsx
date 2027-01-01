import { FocusView } from "@nessa-ui/react/focus-view"
import type { FoundRequests } from "../../../requests/application/found-requests"
import { RequestsView } from "../../../requests/ui/requests-view"
import { useRequestsPage } from "../../../requests/ui/use-requests-page"
import { IconButton } from "../../../ui/icon-button"
import { turnOf } from "../../../ui/use-chat-look"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectSession, selectTranscript } from "../../adapters/store/selectors"
import { servicesAt, type CompanionRef } from "../../model/companion"
import { keepsEscape, type ViewFrame } from "./view-frame"

export function ChatRequests({
  sessionId,
  companion,
  frame,
  here,
}: {
  sessionId: string
  companion: CompanionRef
  frame: ViewFrame
  here: FoundRequests
}) {
  const chat = useWorkspaceSelector((state) => selectSession(state, sessionId))
  const at = useWorkspaceSelector((state) =>
    servicesAt(selectTranscript(state, sessionId)?.companions),
  )
  const { page, did } = useRequestsPage({
    source: here,
    sessionId,
    project: chat?.channelId ?? "",
    turn: turnOf(chat),
    servicesAt: at,
  })
  return (
    <FocusView
      container={frame.container}
      open
      onOpenChange={(next) => {
        if (!next) frame.onClose()
      }}
      onEscapeKeyDown={keepsEscape}
      title="API"
      description={chat?.title}
      className="artifact-view"
      data-companion-view={companion.view}
      sideChat={frame.sideChat}
      toolbar={
        <div className="artifact-toolbar">
          <span className="artifact-toolbar-title">API</span>
          <span className="artifact-toolbar-spacer" />
          <IconButton
            icon="refresh"
            label="Look again"
            disabled={page.asking.some(({ about }) => about === "find")}
            onClick={() => did({ did: "look" })}
          />
        </div>
      }
    >
      <RequestsView page={page} did={did} />
    </FocusView>
  )
}
