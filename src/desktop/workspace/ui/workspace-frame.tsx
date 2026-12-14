/**
 * What a layout lends the components it arranges: the chords it binds (for
 * menu labels), its quick switcher if it has one, and which channel its session list shows, so a
 * conversation's heading need not repeat it. The frame's functions keep
 * their identity for the layout's life; the listed channel is its own
 * context, so a change of view renders only the headings.
 */
import { createContext, useContext } from "react"
import type { PaneKey } from "../../split-panes/model/pane-layout"
import type { EdgePeekControls } from "../../adapters/use-edge-peek"
import type { ChannelSettingsPage } from "./channel-settings/channel-settings-sheet"

/** Everything a key or a menu can ask of a layout. */
export type ShortcutCommand =
  | "toggleSidebar"
  | "toggleSessionList"
  | "togglePanel"
  | "newSession"
  | "newSessionBeside"
  | "newTerminal"
  | "splitRight"
  | "splitDown"
  | "closePane"
  | "search"
  | "switcher"
  | "openBeside"
  | "focusPane1"
  | "focusPane2"
  | "focusPane3"
  | "focusPane4"
  | "focusPrevious"
  | "focusNext"
  | "moveLeft"
  | "moveRight"
  | "moveUp"
  | "moveDown"
  | "showOverview"
  | "toggleChatDetails"

export interface ChannelSettingsOpenOptions {
  readonly page?: ChannelSettingsPage
  readonly home?: HTMLElement | null
  readonly onClosed?: () => void
}

export interface OpenTerminalOptions {
  readonly channelId?: string
  readonly beside?: boolean
  readonly target?: PaneKey
  readonly isCurrent?: () => boolean
  readonly show?: (terminalId: string) => void
  readonly onOpened?: (terminalId: string) => void
  readonly onSettled?: () => void
}

export interface WorkspaceFrame {
  /** The chord bound to a command in this layout, written out; none when it has none. */
  shortcut(command: ShortcutCommand): string | undefined
  /** Opens the window's quick switcher: to jump, or to pick what opens beside. */
  openSwitcher: (mode: "open" | "split") => void
  /** Brings a session's row into view and focus, once a reveal has opened its channel. */
  showRow(sessionId: string): void
  openChannelSettings(channelId: string, options?: ChannelSettingsOpenOptions): void
  showTerminals(channelId?: string): void
  openTerminal?: (options?: OpenTerminalOptions) => void
}

const FrameContext = createContext<WorkspaceFrame>({
  shortcut: () => undefined,
  openSwitcher: () => undefined,
  showRow: () => undefined,
  openChannelSettings: () => undefined,
  showTerminals: () => undefined,
})

export const WorkspaceFrameProvider = FrameContext.Provider
export const useWorkspaceFrame = () => useContext(FrameContext)

/** The channel the session list shows beside the panes, if it shows one. */
const ListedChannelContext = createContext<string | null>(null)
export const ListedChannelProvider = ListedChannelContext.Provider
export const useListedChannel = () => useContext(ListedChannelContext)

/**
 * The folded sidebar's Dock-style reveal (`useEdgePeek`), for the sidebar to
 * take part in: shown over the panes while the pointer or focus is in it.
 */
const SidebarPeekContext = createContext<EdgePeekControls | null>(null)
export const SidebarPeekProvider = SidebarPeekContext.Provider
export const useSidebarPeek = () => useContext(SidebarPeekContext)
