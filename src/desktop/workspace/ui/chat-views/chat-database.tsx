import { FocusView } from "@nessa-ui/react/focus-view"
import type { DatabasesSource } from "../../../databases/application/ports"
import { DatabaseView } from "../../../databases/ui/database-view"
import { useDatabasePage } from "../../../databases/ui/use-database-page"
import { IconButton } from "../../../ui/icon-button"
import { turnOf } from "../../../ui/use-chat-look"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectSession } from "../../adapters/store/selectors"
import type { CompanionRef } from "../../model/companion"
import { keepsEscape, type ViewFrame } from "./view-frame"

export function ChatDatabase({
  sessionId,
  companion,
  frame,
  here,
}: {
  sessionId: string
  companion: CompanionRef
  frame: ViewFrame
  here: DatabasesSource
}) {
  const chat = useWorkspaceSelector((state) => selectSession(state, sessionId)?.title)
  const turn = useWorkspaceSelector((state) => turnOf(selectSession(state, sessionId)))
  const { page, did } = useDatabasePage({ source: here, sessionId, turn })
  return (
    <FocusView
      container={frame.container}
      open
      onOpenChange={(next) => {
        if (!next) frame.onClose()
      }}
      onEscapeKeyDown={keepsEscape}
      title="Database"
      description={chat}
      className="artifact-view"
      data-companion-view={companion.view}
      sideChat={frame.sideChat}
      toolbar={
        <div className="artifact-toolbar">
          <span className="artifact-toolbar-title">Database</span>
          <span className="artifact-toolbar-spacer" />
          <IconButton
            icon="refresh"
            label="Read again"
            disabled={page.waiting !== undefined}
            onClick={() => did({ did: "again" })}
          />
        </div>
      }
    >
      <DatabaseView page={page} did={did} isWorking={turn === "working"} />
    </FocusView>
  )
}
