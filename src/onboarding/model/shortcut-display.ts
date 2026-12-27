export type ShortcutPlatform = "apple" | "windows" | "linux"

const MODIFIERS: Readonly<Record<ShortcutPlatform, Readonly<Record<string, string>>>> =
  Object.freeze({
    apple: Object.freeze({
      cmdorctrl: "⌘",
      commandorcontrol: "⌘",
      cmd: "⌘",
      command: "⌘",
      super: "⌘",
      meta: "⌘",
      ctrl: "⌃",
      control: "⌃",
      alt: "⌥",
      option: "⌥",
      shift: "⇧",
    }),
    windows: Object.freeze({
      cmdorctrl: "Ctrl",
      commandorcontrol: "Ctrl",
      cmd: "Ctrl",
      command: "Ctrl",
      super: "Win",
      meta: "Win",
      ctrl: "Ctrl",
      control: "Ctrl",
      alt: "Alt",
      option: "Alt",
      shift: "Shift",
    }),
    linux: Object.freeze({
      cmdorctrl: "Ctrl",
      commandorcontrol: "Ctrl",
      cmd: "Ctrl",
      command: "Ctrl",
      super: "Super",
      meta: "Super",
      ctrl: "Ctrl",
      control: "Ctrl",
      alt: "Alt",
      option: "Alt",
      shift: "Shift",
    }),
  })

const NAMED_KEYS: Readonly<Record<ShortcutPlatform, Readonly<Record<string, string>>>> =
  Object.freeze({
    apple: Object.freeze({
      enter: "↩",
      return: "↩",
      space: "Space",
      escape: "esc",
      esc: "esc",
      tab: "⇥",
      backspace: "⌫",
      delete: "⌦",
      up: "↑",
      down: "↓",
      left: "←",
      right: "→",
    }),
    windows: Object.freeze({ escape: "Esc", esc: "Esc" }),
    linux: Object.freeze({ escape: "Esc", esc: "Esc" }),
  })

function spelling(
  table: Readonly<Record<string, string>>,
  token: string,
): string | undefined {
  return Object.hasOwn(table, token) ? table[token] : undefined
}

export function acceleratorKeys(keys: string, platform: ShortcutPlatform): string[] {
  return keys
    .split("+")
    .map((part) => part.trim())
    .filter((part) => part.length > 0)
    .map((part) => {
      const token = part.toLowerCase()
      const written =
        spelling(MODIFIERS[platform], token) ?? spelling(NAMED_KEYS[platform], token)
      if (written) return written
      return part.length === 1 ? part.toUpperCase() : part
    })
}

export function formatAccelerator(keys: string, platform: ShortcutPlatform): string {
  const written = acceleratorKeys(keys, platform)
  return platform === "apple" ? written.join("") : written.join("+")
}

export interface HeldKeys {
  meta: boolean
  ctrl: boolean
  alt: boolean
  shift: boolean
  key?: string
}

export const NOTHING_HELD: HeldKeys = Object.freeze({
  meta: false,
  ctrl: false,
  alt: false,
  shift: false,
})

function tokenHeld(token: string, platform: ShortcutPlatform, held: HeldKeys): boolean {
  switch (token) {
    case "cmdorctrl":
    case "commandorcontrol":
    case "cmd":
    case "command":
      return platform === "apple" ? held.meta : held.ctrl
    case "super":
    case "meta":
      return held.meta
    case "ctrl":
    case "control":
      return held.ctrl
    case "alt":
    case "option":
      return held.alt
    case "shift":
      return held.shift
    default:
      return held.key === token
  }
}

export function heldAcceleratorKeys(
  keys: string,
  platform: ShortcutPlatform,
  held: HeldKeys,
): boolean[] {
  return keys
    .split("+")
    .map((part) => part.trim())
    .filter((part) => part.length > 0)
    .map((part) => tokenHeld(part.toLowerCase(), platform, held))
}
