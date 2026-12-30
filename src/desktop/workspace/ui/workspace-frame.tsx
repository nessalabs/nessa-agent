import { createContext, useContext } from "react"
import type { PaneKey } from "../../split-panes/model/pane-layout"
import type { EdgePeekControls } from "../../adapters/use-edge-peek"
import type { ChannelSettingsPage } from "./channel-settings/channel-settings-sheet"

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
  | "goBack"
  | "goForward"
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
  readonly onSettled?: () => void
}

export interface WorkspaceFrame {
  shortcut(command: ShortcutCommand): string | undefined
  openSwitcher: (mode: "open" | "split") => void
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

const ListedChannelContext = createContext<string | null>(null)
export const ListedChannelProvider = ListedChannelContext.Provider
export const useListedChannel = () => useContext(ListedChannelContext)

const SidebarPeekContext = createContext<EdgePeekControls | null>(null)
export const SidebarPeekProvider = SidebarPeekContext.Provider
export const useSidebarPeek = () => useContext(SidebarPeekContext)
