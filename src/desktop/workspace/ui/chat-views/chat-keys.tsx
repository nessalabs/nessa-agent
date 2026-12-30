import { useMemo, useState } from "react"
import { FocusView } from "@nessa-ui/react/focus-view"
import type { NamedSecretsGateway } from "../../../secrets/application/key-names"
import { AsksInKeys, keysOfChat, useChatKeys } from "../../../secrets"
import { ChatKeysView } from "../../../secrets/ui/chat-keys-view"
import { IconButton } from "../../../ui/icon-button"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectSession, selectTranscript } from "../../adapters/store/selectors"
import type { CompanionRef } from "../../model/companion"
import { viewsShown } from "../../model/transcript"
import { AgentViews } from "../transcript/agent-views"
import type { ViewFrame } from "./view-frame"

const onThePage: ReadonlySet<string> = new Set()

export function ChatKeys({
  sessionId,
  companion,
  frame,
  here,
}: {
  sessionId: string
  companion: CompanionRef
  frame: ViewFrame
  here: NamedSecretsGateway
}) {
  const chat = useWorkspaceSelector((state) => selectSession(state, sessionId)?.title)
  const messages = useWorkspaceSelector(
    (state) => selectTranscript(state, sessionId)?.messages,
  )
  const known = useChatKeys(sessionId)
  const keys = useMemo(
    () => keysOfChat(known.saved, viewsShown(messages ?? [])),
    [known.saved, messages],
  )
  const [adding, setAdding] = useState(false)
  const isDrawn = known.saved !== undefined
  const asked = useMemo(
    () => new Set(isDrawn ? keys.asked.map(({ viewId }) => viewId) : []),
    [isDrawn, keys],
  )
  return (
    <AsksInKeys value={asked}>
      <FocusView
        container={frame.container}
        open
        onOpenChange={(next) => {
          if (!next) frame.onClose()
        }}
        onEscapeKeyDown={(event) => {
          const at = event.target
          if (at instanceof Element && at.closest("[data-escape-cancels]"))
            event.preventDefault()
        }}
        title="Keys"
        description={chat}
        className="artifact-view"
        data-companion-view={companion.view}
        sideChat={frame.sideChat}
        toolbar={
          <div className="artifact-toolbar">
            <span className="artifact-toolbar-title">Keys</span>
            <span className="artifact-toolbar-spacer" />
            <IconButton
              icon="add"
              label="Add a key"
              disabled={adding || known.saved === undefined}
              onClick={() => setAdding(true)}
            />
          </div>
        }
      >
        <ChatKeysView
          gateway={here}
          sessionId={sessionId}
          known={known}
          keys={keys}
          adding={adding}
          onAdding={setAdding}
        >
          <AsksInKeys value={onThePage}>
            <AgentViews sessionId={sessionId} views={keys.asked} />
          </AsksInKeys>
        </ChatKeysView>
      </FocusView>
    </AsksInKeys>
  )
}
