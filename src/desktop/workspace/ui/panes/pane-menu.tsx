import { useContext, type ReactNode } from "react"
import {
  canNudge,
  canOpenBeside,
  closePane,
  equalizePanes,
  focusPane,
  newSession,
  nudgePane,
  revealSession,
} from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import {
  selectPaneClosable,
  selectPaneCount,
  selectSession,
} from "../../adapters/store/selectors"
import type { Direction, PaneKey } from "../../../split-panes/model/pane-layout"
import { useHeaderImage } from "../../../adapters/header-image"
import { DesktopIcon, type DesktopIconRole } from "../../../ui/icons"
import {
  MenuItem,
  MenuLabel,
  MenuRadioGroup,
  MenuRadioItem,
  MenuSeparator,
  MenuShortcut,
} from "../../../ui/menu"
import { useTranscriptViewPreference } from "../../adapters/storage/transcript-view-preference"
import { transcriptViews, type TranscriptView } from "../../model/transcript-view"
import { OpenSimulatorItem } from "../chat-views/open-simulator-item"
import { HandoverItems } from "../handover/handover-items"
import { ChatCommandItems } from "../chat-commands"
import { useTerminalSource } from "../terminals/terminal-source"
import { useOpenTerminal } from "../terminals/use-open-terminal"
import { RemindItem } from "../../../issues/ui/set-aside"
import { SideChatItem } from "./side-chat"
import { PaneParkingContext } from "./pane-parking"
import { useWorkspaceFrame, type ShortcutCommand } from "../workspace-frame"

const viewIcons: Record<TranscriptView, DesktopIconRole> = {
  detailed: "transcriptDetailed",
  compact: "transcriptCompact",
}

const moves: readonly [Direction, string, ShortcutCommand, DesktopIconRole][] = [
  ["left", "Move left", "moveLeft", "moveLeft"],
  ["right", "Move right", "moveRight", "moveRight"],
  ["up", "Move up", "moveUp", "moveUp"],
  ["down", "Move down", "moveDown", "moveDown"],
]

export function PaneMenuItems({
  pane,
  sessionId,
  moves: offerMoves,
  onChooseHeaderPicture,
  openBrowser,
  onStartSideChat,
}: {
  pane: PaneKey
  sessionId: string
  moves: boolean
  onChooseHeaderPicture: () => void
  openBrowser?: () => void
  onStartSideChat: () => void
}) {
  const [picture, , clearPicture] = useHeaderImage()
  const [view, chooseView] = useTranscriptViewPreference()
  const dispatch = useWorkspaceDispatch()
  const frame = useWorkspaceFrame()
  const parking = useContext(PaneParkingContext)
  const terminals = useTerminalSource()
  const openTerminal = useOpenTerminal()
  const count = useWorkspaceSelector(selectPaneCount)
  const listed = useWorkspaceSelector(
    (state) => selectSession(state, sessionId) !== undefined,
  )
  const sessionChannelId = useWorkspaceSelector((state) => {
    const session = selectSession(state, sessionId)
    if (session) return session.channelId
    return Object.hasOwn(state.workspace.drafts, sessionId)
      ? state.workspace.drafts[sessionId]?.channelId
      : undefined
  })
  const multi = count > 1
  const closable = useWorkspaceSelector((state) => selectPaneClosable(state, pane))
  const shortcut = (command: ShortcutCommand): ReactNode => {
    const label = frame.shortcut(command)
    return label ? <MenuShortcut>{label}</MenuShortcut> : null
  }
  const fits = (side: "right" | "bottom") =>
    dispatch(canOpenBeside({ target: pane, side }))
  const besideFits = dispatch(canOpenBeside({ target: pane }))
  const split = (beside: "right" | "bottom") =>
    dispatch(newSession({ beside, target: pane }))
  return (
    <>
      <HandoverItems sessionId={sessionId}>
        <MenuSeparator />
      </HandoverItems>
      {listed ? (
        <>
          <RemindItem sessionId={sessionId} />
          <MenuSeparator />
        </>
      ) : null}
      <MenuItem disabled={!fits("right")} onSelect={() => split("right")}>
        <DesktopIcon name="splitRight" />
        Split right
        {shortcut("splitRight")}
      </MenuItem>
      <MenuItem disabled={!fits("bottom")} onSelect={() => split("bottom")}>
        <DesktopIcon name="splitDown" />
        Split down
        {shortcut("splitDown")}
      </MenuItem>
      <MenuItem
        onSelect={() => {
          dispatch(focusPane({ pane }))
          frame.openSwitcher(besideFits ? "split" : "open")
        }}
      >
        <DesktopIcon name={besideFits ? "openBeside" : "open"} />
        {besideFits ? "Open beside…" : "Open here…"}
        {besideFits ? shortcut("openBeside") : null}
      </MenuItem>
      {terminals ? (
        <MenuItem
          data-open-terminal-beside=""
          onSelect={() => {
            dispatch(focusPane({ pane }))
            openTerminal({
              ...(sessionChannelId ? { channelId: sessionChannelId } : {}),
              beside: besideFits,
              ...(besideFits ? { target: pane } : {}),
            })
          }}
        >
          <DesktopIcon name="terminal" />
          {besideFits ? "Open terminal beside" : "Open terminal"}
        </MenuItem>
      ) : null}
      {openBrowser && (
        <MenuItem onSelect={openBrowser}>
          <DesktopIcon name="openBeside" />
          Open browser tab
        </MenuItem>
      )}
      <SideChatItem sessionId={sessionId} onStart={onStartSideChat} />
      <OpenSimulatorItem sessionId={sessionId} begun={listed} />
      {multi && offerMoves ? (
        <>
          <MenuSeparator />
          {moves.map(([direction, label, command, icon]) => (
            <MenuItem
              key={direction}
              disabled={!dispatch(canNudge({ pane, direction }))}
              onSelect={() => dispatch(nudgePane({ pane, direction }))}
            >
              <DesktopIcon name={icon} />
              {label}
              {shortcut(command)}
            </MenuItem>
          ))}
        </>
      ) : null}
      {multi || listed ? <MenuSeparator /> : null}
      {multi ? (
        <MenuItem onSelect={() => dispatch(equalizePanes())}>
          <DesktopIcon name="evenOut" />
          Even out panes
        </MenuItem>
      ) : null}
      {listed ? (
        <MenuItem
          onSelect={() => {
            dispatch(revealSession({ sessionId }))
            frame.showRow(sessionId)
          }}
        >
          <DesktopIcon name="sidebar" />
          Show in sidebar
        </MenuItem>
      ) : null}
      <MenuSeparator />
      <MenuLabel>Transcript</MenuLabel>
      <MenuRadioGroup
        value={view}
        onValueChange={(next) => {
          const chosen = transcriptViews.find((each) => each.id === next)
          if (chosen) chooseView(chosen.id)
        }}
      >
        {transcriptViews.map((each) => (
          <MenuRadioItem key={each.id} value={each.id}>
            <DesktopIcon name={viewIcons[each.id]} />
            {each.label}
          </MenuRadioItem>
        ))}
      </MenuRadioGroup>
      <MenuSeparator />
      <MenuItem onSelect={onChooseHeaderPicture}>
        <DesktopIcon name="picture" />
        Choose header picture…
      </MenuItem>
      {picture ? (
        <MenuItem onSelect={clearPicture}>
          <DesktopIcon name="delete" />
          Remove header picture
        </MenuItem>
      ) : null}
      <MenuSeparator />
      {parking?.offers(pane) ? (
        <MenuItem onSelect={() => parking.park(pane)}>
          <DesktopIcon name="park" />
          Park
          <MenuShortcut>{parking.shortcut}</MenuShortcut>
        </MenuItem>
      ) : null}
      <MenuItem disabled={!closable} onSelect={() => dispatch(closePane({ pane }))}>
        <DesktopIcon name="closePane" />
        Close pane
        {shortcut("closePane")}
      </MenuItem>
      <ChatCommandItems sessionId={sessionId} pane={pane} />
    </>
  )
}
