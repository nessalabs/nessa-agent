import { useMemo, useState } from "react"
import { FocusView } from "@nessa-ui/react/focus-view"
import type { NamedSecretsGateway } from "../../../secrets/application/key-names"
import { keysOfChat, useChatKeys } from "../../../secrets"
import { ChatKeysView } from "../../../secrets/ui/chat-keys-view"
import { IconButton } from "../../../ui/icon-button"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectSession, selectTranscript } from "../../adapters/store/selectors"
import type { CompanionRef } from "../../model/companion"
import { viewsShown } from "../../model/transcript"
import { AgentViews } from "../transcript/agent-views"
import type { ViewFrame } from "./view-frame"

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
  return (
    <FocusView
      container={frame.container}
      open
      onOpenChange={(next) => {
        if (!next) frame.onClose()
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
        <AgentViews sessionId={sessionId} views={keys.asked} />
      </ChatKeysView>
    </FocusView>
  )
}
