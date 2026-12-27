import type * as React from "react"

/**
 * The window's icon vocabulary. It mirrors the icon contract in nessa_ui's
 * design-system contract ("Icon ownership", "React 19 public API"):
 *
 * | here                   | nessa_ui               |
 * | ---------------------- | ---------------------- |
 * | `DesktopIconProps`     | `NessaIconProps`       |
 * | `DesktopIconComponent` | `NessaIconComponent`   |
 * | `DesktopIconRole`      | `NessaIconRole`, plus the app's own roles |
 * | `DesktopIconOverrides` | `NessaIconOverrides`   |
 * | `DesktopIconProvider`  | `NessaIconProvider`    |
 * | `useDesktopIcon`       | `useNessaIcon`         |
 *
 * nessa_ui has not built that contract yet, so it lives here until it does;
 * then these become its types, with the app's roles as an extension.
 *
 * A family owns each role's artwork, viewbox, and stroke. The component that
 * shows an icon owns its size, colour (icons draw in `currentColor`),
 * animation, `aria-hidden`, and the accessible name of an icon-only control.
 */
export type DesktopIconProps = Omit<React.ComponentPropsWithRef<"svg">, "children"> & {
  size?: number | string
}

export type DesktopIconComponent = (props: DesktopIconProps) => React.ReactNode

/** nessa_ui's roles, by the names its contract gives them. */
const designSystemRoles = [
  "check",
  "close",
  "chevronDown",
  "chevronUp",
  "chevronLeft",
  "chevronRight",
  "moreHorizontal",
] as const

/** What the window's own chrome needs icons for, named by meaning rather than by picture. */
const desktopRoles = [
  // Window and panes
  "sidebar",
  "panelRight",
  "chatContext",
  // A published file's own window, app and listing
  "openWindow",
  "installApp",
  "refresh",
  // Where a chat's agent runs
  "device",
  "phone",
  "tablet",
  "cloudDevice",
  "server",
  "update",
  "openInBrowser",
  "sessionList",
  "splitRight",
  "splitDown",
  "maximize",
  "restore",
  "back",
  "forward",
  "home",
  "search",
  // Sessions and channels
  "newSession",
  "add",
  "channel",
  "privateChannel",
  "needsYou",
  "ownWords",
  "rethink",
  "failed",
  "archive",
  "delete",
  "quote",
  "comment",
  // Composer
  "send",
  "stop",
  // Auto-pick: when it picks, and holding or letting it go.
  "timer",
  "pause",
  "resume",
  "attach",
  "folder",
  "folderAdd",
  "library",
  "thinking",
  "fast",
  "access",
  "enter",
  // A voice call from the composer
  "voice",
  "microphone",
  "microphoneOff",
  "speaker",
  "speakerOff",
  "call",
  "endCall",
  // The home header's picture
  "customize",
  "zoomIn",
  "zoomOut",
  // What an agent did
  "file",
  "edit",
  "terminal",
  "copy",
  // What a terminal is: where it runs, its folder, its shell
  "details",
  // A website, where its own icon cannot be shown
  "site",
  "downloads",
  "privateBrowsing",
  "history",
  // Settings categories
  "preferences",
  "appearance",
  "workspace",
  "chatSettings",
  "model",
  "connections",
  "privacy",
  "teams",
  "steps",
  "advanced",
  "about",
  // An account's actions in Settings
  "repositories",
  "disconnect",
  // Menu rows: a pane's, a session's, the header's, the overview filter's
  "open",
  "openBeside",
  "newTab",
  "closePane",
  "moveLeft",
  "moveRight",
  "moveUp",
  "moveDown",
  "evenOut",
  "picture",
  "night",
  "daylight",
  "transcriptDetailed",
  "transcriptCompact",
  "position",
  "rename",
  "pin",
  "unpin",
  "bookmark",
  "fork",
  "share",
  "handOff",
  "handBack",
  "ongoing",
  "anyTime",
  "today",
  "lastWeek",
  "lastMonth",
  "tag",
  "decision",
  "branch",
  "sort",
  "dashboardKind",
  "textKind",
  "wordKind",
  "spreadsheetKind",
  "slidesKind",
  "pdfKind",
  "videoKind",
  "audioKind",
  "codeKind",
  "dataKind",
  "archiveKind",
  "otherKind",
] as const

export const desktopIconRoles = [...designSystemRoles, ...desktopRoles] as const

export type DesktopIconRole = (typeof desktopIconRoles)[number]

/** Some roles drawn differently; a provider merges these over what it inherits. */
export type DesktopIconOverrides = Partial<Record<DesktopIconRole, DesktopIconComponent>>

/** A whole family: every role drawn, so it can stand in as the built-in default. */
export type DesktopIconFamily = Record<DesktopIconRole, DesktopIconComponent>
