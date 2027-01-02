import type { ReactNode } from "react"
import { shallowEqual } from "react-redux"
import { paneShowingSession } from "../application/workspace-state"
import { knownToSource } from "../model/revision"
import {
  archiveSession,
  closePane,
  forkSession,
  openBeside,
  openSession,
  openShare,
  pinSession,
  startSideChat,
} from "../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../adapters/store/hooks"
import {
  selectPaneCount,
  selectPanes,
  selectPinnable,
  selectSession,
  selectShareable,
  selectTakesMessages,
} from "../adapters/store/selectors"
import { useBesidePreference } from "../../adapters/window-preferences"
import { DesktopIcon } from "../../ui/icons"
import { MenuItem, MenuSeparator, MenuShortcut } from "../../ui/menu"
import { isMac } from "../../adapters/platform"
import { commandKey, commandLabel } from "../../model/keyboard"
import { HandoverItems } from "./handover/handover-items"
import { ChatCommandItems } from "./chat-commands"
import { OpenSimulatorItem } from "./chat-views/open-simulator-item"
import { SideChatItem } from "./panes/side-chat"
import { CopyLinkItem } from "./copy-link"
import { RemindItem } from "../../issues/ui/set-aside"
import { sharedHere, useSharePeople } from "./share-people"

export function useBesideKey(): {
  on: boolean
  asks: (event: { metaKey: boolean; ctrlKey: boolean }) => boolean
} {
  const [preference] = useBesidePreference()
  const on = preference === "on"
  return { on, asks: (event) => on && commandKey(event, isMac) }
}

export function useOpenFromRow() {
  const dispatch = useWorkspaceDispatch()
  const besideKey = useBesideKey()
  const open = (sessionId: string) => dispatch(openSession({ sessionId }))
  const beside = (sessionId: string) => dispatch(openBeside({ sessionId }))
  return {
    open,
    beside,
    besideKey,
    activate: (event: { metaKey: boolean; ctrlKey: boolean }, sessionId: string) =>
      besideKey.asks(event) ? beside(sessionId) : open(sessionId),
  }
}

export function SessionMenuItems({
  sessionId,
  navigation = true,
  onRename,
  onDelete,
  children,
}: {
  sessionId: string
  navigation?: boolean
  onRename?: () => void
  onDelete?: () => void
  children?: ReactNode
}) {
  const dispatch = useWorkspaceDispatch()
  const { open, beside, besideKey } = useOpenFromRow()
  const { pinned, begun, title } = useWorkspaceSelector((state) => {
    const session = selectSession(state, sessionId)
    return {
      pinned: session?.pinned === true,
      title: session?.title ?? "this chat",
      begun: session !== undefined && knownToSource(session),
    }
  }, shallowEqual)
  const { count, pane } = useWorkspaceSelector((state) => {
    const panes = selectPanes(state)
    return {
      count: selectPaneCount(state),
      pane: panes ? paneShowingSession(panes, sessionId)?.key : undefined,
    }
  }, shallowEqual)
  const shareable = useWorkspaceSelector(selectShareable)
  const isPinnable = useWorkspaceSelector(selectPinnable)
  const isTaking = useWorkspaceSelector((state) => selectTakesMessages(state, sessionId))
  const sharing = useSharePeople()
  const here = sharedHere(sessionId)
  const sharePeople =
    here === undefined || sharing === null
      ? null
      : () => sharing({ kind: "session", id: here, name: title })
  const shown = pane !== undefined
  return (
    <>
      {navigation ? (
        <>
          <MenuItem onSelect={() => open(sessionId)}>
            <DesktopIcon name="open" />
            Open
            <MenuShortcut>↩</MenuShortcut>
          </MenuItem>
          <MenuItem onSelect={() => beside(sessionId)}>
            <DesktopIcon name="openBeside" />
            Open beside
            {besideKey.on ? (
              <MenuShortcut>{commandLabel(isMac)}Click</MenuShortcut>
            ) : null}
          </MenuItem>
          {shown && count > 1 ? (
            <MenuItem onSelect={() => dispatch(closePane({ pane }))}>
              <DesktopIcon name="closePane" />
              Close pane
            </MenuItem>
          ) : null}
          <MenuSeparator />
        </>
      ) : null}
      {onRename ? (
        <MenuItem disabled={!begun} onSelect={onRename}>
          <DesktopIcon name="rename" />
          Rename
        </MenuItem>
      ) : null}
      {isPinnable ? (
        <MenuItem
          data-close-immediately=""
          disabled={!begun}
          onSelect={() =>
            void dispatch(pinSession({ sessionId, pinned: !pinned, initiator: "person" }))
          }
        >
          <DesktopIcon name={pinned ? "unpin" : "pin"} />
          {pinned ? "Unpin" : "Pin"}
        </MenuItem>
      ) : null}
      <RemindItem sessionId={sessionId} />
      <MenuItem
        disabled={!begun || !isTaking}
        onSelect={() => void dispatch(forkSession({ sessionId, initiator: "person" }))}
      >
        <DesktopIcon name="fork" />
        Fork
      </MenuItem>
      <SideChatItem
        sessionId={sessionId}
        onStart={() => void dispatch(startSideChat({ sessionId, initiator: "person" }))}
      />
      <OpenSimulatorItem sessionId={sessionId} begun={begun} />
      <CopyLinkItem sessionId={sessionId} disabled={!begun} />
      {sharePeople ? (
        <MenuItem disabled={!begun} data-share-people onSelect={sharePeople}>
          <DesktopIcon name="share" />
          Share…
        </MenuItem>
      ) : null}
      {shareable ? (
        <MenuItem
          disabled={!begun}
          onSelect={() => void dispatch(openShare({ sessionId }))}
        >
          {sharePeople ? null : <DesktopIcon name="share" />}
          {sharePeople ? "Share with a device…" : "Share…"}
        </MenuItem>
      ) : null}
      <HandoverItems sessionId={sessionId} />
      <MenuSeparator />
      <MenuItem
        data-close-immediately=""
        disabled={!begun}
        onSelect={() => void dispatch(archiveSession({ sessionId, initiator: "person" }))}
      >
        <DesktopIcon name="archive" />
        Archive
      </MenuItem>
      {onDelete ? (
        <MenuItem disabled={!begun} onSelect={onDelete}>
          <DesktopIcon name="delete" />
          Delete…
        </MenuItem>
      ) : null}
      {children}
      <ChatCommandItems sessionId={sessionId} />
    </>
  )
}
