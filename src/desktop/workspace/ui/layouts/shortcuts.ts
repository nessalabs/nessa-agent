/**
 * The window's keyboard, as data: which chord asks for which command. The
 * keyboard hook runs these and every menu and tooltip labels itself from
 * them, so a chord is named only where it works.
 */
import type { Chord } from "../../../model/keyboard"
import type { Binding } from "../../../adapters/key-bindings"
import type { ShortcutCommand } from "../workspace-frame"

const bind = (chord: Chord, command: ShortcutCommand): Binding<ShortcutCommand> => ({
  chord,
  command,
})

/**
 * The window's keyboard, the same in both layouts: the only difference
 * between them is the sidebar's composition, never a key. ⌘K jumps anywhere
 * and ⌘\\ picks what opens beside (the quick switcher, in both); ⌘F searches
 * the session list where there is one, and jumps where there is not.
 */
export const workspaceShortcuts: readonly Binding<ShortcutCommand>[] = [
  bind({ code: "KeyB", command: true }, "toggleSidebar"),
  bind({ code: "KeyS", command: true, alt: true }, "toggleSessionList"),
  // ⌥⌘B: the sidebar's ⌘B, for the panel on the other side.
  bind({ code: "KeyB", command: true, alt: true }, "togglePanel"),
  bind({ code: "KeyI", command: true, alt: true }, "toggleChatDetails"),
  bind({ code: "KeyN", command: true }, "newSession"),
  bind({ code: "KeyN", command: true, shift: true }, "newSessionBeside"),
  // A shell in the channel in front, opened as a session opens.
  bind({ code: "KeyJ", command: true }, "newTerminal"),
  // Splits the chat in front: a new session beside it.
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
  // ⇧⌘[ and ⇧⌘], as tabs step elsewhere; ⌘[ and ⌘] are Back and Forward's.
  bind({ code: "BracketLeft", command: true, shift: true }, "focusPrevious"),
  bind({ code: "BracketRight", command: true, shift: true }, "focusNext"),
  // ⌃⌥ and an arrow moves the pane itself.
  bind({ code: "ArrowLeft", control: true, alt: true }, "moveLeft"),
  bind({ code: "ArrowRight", control: true, alt: true }, "moveRight"),
  bind({ code: "ArrowUp", control: true, alt: true }, "moveUp"),
  bind({ code: "ArrowDown", control: true, alt: true }, "moveDown"),
  // The Agents overview, as its sidebar entry opens it: a place, so ⇧⌘A again
  // keeps it. ⌘0 is the window's zoom back to 100% (`adapters/window-zoom.ts`).
  bind({ code: "KeyA", command: true, shift: true }, "showOverview"),
]

/** What each command is called where the keyboard is listed (Settings › Workspace › Keyboard). */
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
