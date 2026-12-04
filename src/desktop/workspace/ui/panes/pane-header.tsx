import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectChannel, selectDraft, selectSession } from "../../adapters/store/selectors"
import { memo, useCallback, useEffect, useState } from "react"
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuTrigger,
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
} from "../../../ui/menu"
import type { PaneKey } from "../../../split-panes/model/pane-layout"
import { AgentTile } from "../chrome/agent-tile"
import { IconButton } from "../../../ui/icon-button"
import { StatusGlyph } from "../chrome/status-glyph"
import { PaneMenuItems } from "./pane-menu"
import { ClosePaneButton, PaneHeaderFrame } from "./pane-header-frame"
import { useRememberedSession } from "../../adapters/store/remembered-session"
import { offers } from "../../model/viewer"
import { useViewer } from "./use-viewer"
import { ChatContextButton } from "./chat-context-button"
import { tooltip } from "../../../ui/tooltip"
import { useChooseHeaderPicture } from "../../../adapters/header-image"
import {
  headerImageRefusalMs,
  headerImageRefusalText,
  type HeaderImageRefusal,
} from "../../../model/header-image"

/**
 * A pane's title bar: the session's mark, title and state, the button that
 * shows its Chat context beside the chat (`ChatContextButton`, where what
 * each widget plugin draws for the session now lives), then its "…" menu
 * and ×. At the top of a conversation the heading below already says it all,
 * so the name shows only once the heading has scrolled away; a new session's
 * home speaks for itself when alone, and says "New session" beside others. With one pane the bar moves the window; with more
 * it carries the pane to another place. The × keeps its room when there is
 * nothing to close, so the menu never moves.
 */
export const PaneHeader = memo(function PaneHeader({
  pane,
  sessionId,
  multi,
  titleShown,
  context,
  openBrowser,
}: {
  pane: PaneKey
  sessionId: string
  multi: boolean
  openBrowser?: () => void
  titleShown: boolean
  /**
   * Chat context's column in this pane: whether it can show (a new session's
   * home has none), whether it shows, its id, and its toggle.
   */
  context: { available: boolean; shown: boolean; id: string; onToggle: () => void }
}) {
  // Why a picture chosen from this pane's menu was not taken, said briefly in
  // its header: the menu that asked is gone by the time the file dialog answers.
  const [refusal, setRefusal] = useState<string | null>(null)
  const choosePicture = useChooseHeaderPicture({
    onChosen: useCallback(() => setRefusal(null), []),
    onRefused: useCallback(
      (reason: HeaderImageRefusal) => setRefusal(headerImageRefusalText[reason]),
      [],
    ),
  })
  useEffect(() => {
    if (!refusal) return
    const timer = window.setTimeout(() => setRefusal(null), headerImageRefusalMs)
    return () => window.clearTimeout(timer)
  }, [refusal])
  const session = useRememberedSession(sessionId)
  const own = offers("conversation", useViewer(sessionId)).own
  const main = useWorkspaceSelector((state) => {
    const channelId =
      selectSession(state, sessionId)?.channelId ??
      selectDraft(state, sessionId)?.channelId
    const channel = channelId ? selectChannel(state, channelId) : undefined
    return channel?.coordinatorConversationId === sessionId
  })
  const title = session?.title ?? "New session"
  // A conversation names itself once its heading scrolls away. A new
  // session's home is its own greeting alone, but beside other panes every
  // pane says what it is, so it reads "New session".
  const shown = session !== undefined ? titleShown : multi
  return (
    <ContextMenu>
      <ContextMenuTrigger asChild>
        <PaneHeaderFrame
          pane={pane}
          multi={multi}
          nameShown={shown}
          name={
            <>
              {session ? <AgentTile model={session.model} size={16} /> : null}
              <span
                className="workspace-pane-title workspace-truncate"
                {...tooltip(title)}
              >
                {title}
              </span>
              {/* Work shows under the turn and in the sidebar, never up here. */}
              {session && session.status !== "running" ? (
                <StatusGlyph status={session.status} />
              ) : null}
            </>
          }
          accessories={
            <>
              {main ? (
                <span className="workspace-pane-main-agent">Main agent</span>
              ) : null}
              {refusal ? (
                <span className="workspace-pane-refusal" role="status">
                  {refusal}
                </span>
              ) : null}
            </>
          }
          actions={
            <>
              {own && context.available ? (
                <ChatContextButton
                  shown={context.shown}
                  controls={context.id}
                  onToggle={context.onToggle}
                />
              ) : null}
              {own ? (
                <DropdownMenu>
                  <DropdownMenuTrigger asChild>
                    <IconButton
                      icon="moreHorizontal"
                      label="Pane Actions"
                      draggable={false}
                    />
                  </DropdownMenuTrigger>
                  <DropdownMenuContent align="end" sideOffset={6}>
                    <PaneMenuItems
                      pane={pane}
                      sessionId={sessionId}
                      moves={false}
                      openBrowser={openBrowser}
                      onChooseHeaderPicture={choosePicture}
                    />
                  </DropdownMenuContent>
                </DropdownMenu>
              ) : null}
              <ClosePaneButton pane={pane} />
            </>
          }
        />
      </ContextMenuTrigger>
      {own ? (
        <ContextMenuContent>
          <PaneMenuItems
            pane={pane}
            sessionId={sessionId}
            moves
            openBrowser={openBrowser}
            onChooseHeaderPicture={choosePicture}
          />
        </ContextMenuContent>
      ) : null}
    </ContextMenu>
  )
})
