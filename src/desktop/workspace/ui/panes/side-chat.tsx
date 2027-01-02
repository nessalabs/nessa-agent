import { memo, useCallback, useState } from "react"
import { composerFieldSelector } from "../../../model/composer-field"
import { IconButton } from "../../../ui/icon-button"
import { DesktopIcon } from "../../../ui/icons"
import { MenuItem } from "../../../ui/menu"
import { QuietNote } from "../../../ui/quiet-note"
import { focusAfterPaint } from "../../adapters/dom/focus"
import { deleteSession, startSideChat } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import {
  selectSession,
  selectSideChatId,
  selectTakesMessages,
} from "../../adapters/store/selectors"
import { knownToSource } from "../../model/revision"
import { Conversation } from "./conversation"
import "./side-chat.css"

const ignoreHeading = () => {}

const sideChatAttribute = "data-side-chat-of"

function sideChatField(sessionId: string): HTMLElement | null {
  const shown = document.querySelector(
    `[${sideChatAttribute}="${CSS.escape(sessionId)}"]`,
  )
  return shown?.querySelector<HTMLElement>(composerFieldSelector) ?? null
}

export function useStartSideChat(sessionId: string): () => void {
  const dispatch = useWorkspaceDispatch()
  return useCallback(() => {
    void dispatch(startSideChat({ sessionId, initiator: "person" })).then((side) => {
      if (side !== undefined) focusAfterPaint(() => sideChatField(sessionId))
    })
  }, [dispatch, sessionId])
}

export function SideChatItem({
  sessionId,
  onStart,
}: {
  sessionId: string
  onStart: () => void
}) {
  const open = useWorkspaceSelector((state) => selectSideChatId(state, sessionId))
  const isOffered = useWorkspaceSelector((state) => {
    const session = selectSession(state, sessionId)
    return (
      session !== undefined &&
      knownToSource(session) &&
      selectTakesMessages(state, sessionId)
    )
  })
  return (
    <MenuItem disabled={!isOffered} onSelect={onStart}>
      <DesktopIcon name="sideChat" />
      {open === undefined ? "Start side chat" : "Go to side chat"}
    </MenuItem>
  )
}

export const SideChat = memo(function SideChat({
  sessionId,
  sideChatId,
}: {
  sessionId: string
  sideChatId: string
}) {
  const dispatch = useWorkspaceDispatch()
  const [closing, setClosing] = useState<"no" | "asked" | "failed">("no")
  const close = useCallback(() => {
    setClosing("asked")
    void dispatch(
      deleteSession({ sessionId: sideChatId, initiator: "person", saidBy: "caller" }),
    ).then((outcome) => {
      if (outcome !== "sent") setClosing("failed")
    })
  }, [dispatch, sideChatId])
  return (
    <section
      className="workspace-side-chat"
      aria-label="Side chat"
      {...{ [sideChatAttribute]: sessionId }}
    >
      <header className="workspace-side-chat-header">
        <h3>Side chat</h3>
        <IconButton
          icon="close"
          label="Close side chat"
          disabled={closing === "asked"}
          onClick={close}
        />
      </header>
      {closing === "failed" ? (
        <QuietNote>The side chat didn’t close. Try again.</QuietNote>
      ) : null}
      <div className="workspace-side-chat-body">
        <Conversation sessionId={sideChatId} onHeadingVisible={ignoreHeading} />
      </div>
    </section>
  )
})
