import type { Chord } from "../../../model/keyboard"
import type { Binding } from "../../../adapters/key-bindings"
import type { ShortcutCommand } from "../workspace-frame"

const bind = (chord: Chord, command: ShortcutCommand): Binding<ShortcutCommand> => ({
  chord,
  command,
})

export const workspaceShortcuts: readonly Binding<ShortcutCommand>[] = [
  bind({ code: "KeyB", command: true }, "toggleSidebar"),
  bind({ code: "KeyS", command: true, alt: true }, "toggleSessionList"),
  bind({ code: "KeyB", command: true, alt: true }, "togglePanel"),
  bind({ code: "KeyI", command: true, alt: true }, "toggleChatDetails"),
  bind({ code: "KeyN", command: true }, "newSession"),
  bind({ code: "KeyN", command: true, shift: true }, "newSessionBeside"),
  bind({ code: "KeyJ", command: true }, "newTerminal"),
  bind({ code: "KeyD", command: true }, "splitRight"),
  bind({ code: "KeyW", command: true }, "closePane"),
  bind({ code: "Backslash", command: true }, "openBeside"),
  bind({ code: "Backslash", command: true, shift: true }, "splitDown"),
  bind({ code: "KeyK", command: true }, "switcher"),
  bind({ code: "KeyF", command: true }, "search"),
  bind({ code: "Digit1", command: true }, "focusPane1"),
  bind({ code: "Digit2", command: true }, "focusPane2"),
  bind({ code: "Digit3", command: true }, "focusPane3"),
  bind({ code: "Digit4", command: true }, "focusPane4"),
  bind({ code: "BracketLeft", command: true, shift: true }, "focusPrevious"),
  bind({ code: "BracketRight", command: true, shift: true }, "focusNext"),
  bind({ code: "ArrowLeft", control: true, alt: true }, "moveLeft"),
  bind({ code: "ArrowRight", control: true, alt: true }, "moveRight"),
  bind({ code: "ArrowUp", control: true, alt: true }, "moveUp"),
  bind({ code: "ArrowDown", control: true, alt: true }, "moveDown"),
  bind({ code: "KeyA", command: true, shift: true }, "showOverview"),
]

export const shortcutNames: Readonly<Record<ShortcutCommand, string>> = {
  toggleSidebar: "Show or hide the sidebar",
  toggleSessionList: "Show or hide the chat list",
  togglePanel: "Show or hide the panel",
  newSession: "New chat",
  newSessionBeside: "New chat beside",
  newTerminal: "New terminal",
  splitRight: "Split right",
  splitDown: "Split down",
  closePane: "Close pane",
  search: "Search the chat list",
  switcher: "Jump to a chat or project",
  openBeside: "Open a chat beside",
  focusPane1: "Go to pane 1, with no tabs open",
  focusPane2: "Go to pane 2, with no tabs open",
  focusPane3: "Go to pane 3, with no tabs open",
  focusPane4: "Go to pane 4, with no tabs open",
  focusPrevious: "Previous pane",
  focusNext: "Next pane",
  moveLeft: "Move pane left",
  moveRight: "Move pane right",
  moveUp: "Move pane up",
  moveDown: "Move pane down",
  showOverview: "Show every agent at a glance",
  toggleChatDetails: "Show or hide chat details",
}
