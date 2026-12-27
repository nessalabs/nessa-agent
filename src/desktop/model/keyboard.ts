export interface Chord {
  readonly code: string
  readonly command?: boolean
  readonly shift?: boolean
  readonly alt?: boolean
  readonly control?: boolean
}

export type ChordEvent = Pick<
  KeyboardEvent,
  "code" | "metaKey" | "ctrlKey" | "shiftKey" | "altKey"
>

export function macUserAgent(userAgent: string): boolean {
  return /Mac/.test(userAgent)
}

export function commandKey(
  event: { metaKey: boolean; ctrlKey: boolean },
  mac: boolean,
): boolean {
  return mac ? event.metaKey : event.ctrlKey
}

export function matchesChord(event: ChordEvent, chord: Chord, mac: boolean): boolean {
  if (event.code !== chord.code) return false
  if (event.shiftKey !== Boolean(chord.shift) || event.altKey !== Boolean(chord.alt))
    return false
  if (mac)
    return (
      event.metaKey === Boolean(chord.command) && event.ctrlKey === Boolean(chord.control)
    )
  return !event.metaKey && event.ctrlKey === Boolean(chord.command || chord.control)
}

export function chordEvent(chord: Chord, mac: boolean): ChordEvent {
  return {
    code: chord.code,
    metaKey: mac && Boolean(chord.command),
    ctrlKey: mac ? Boolean(chord.control) : Boolean(chord.command || chord.control),
    shiftKey: Boolean(chord.shift),
    altKey: Boolean(chord.alt),
  }
}

export function chordOf(event: ChordEvent, mac: boolean): Chord | undefined {
  if (!mac && event.metaKey) return undefined
  return {
    code: event.code,
    ...(commandKey(event, mac) ? { command: true } : {}),
    ...(event.shiftKey ? { shift: true } : {}),
    ...(event.altKey ? { alt: true } : {}),
    ...(mac && event.ctrlKey ? { control: true } : {}),
  }
}

const keyNames: Record<string, string> = {
  Backslash: "\\",
  BracketLeft: "[",
  BracketRight: "]",
  Comma: ",",
  Equal: "+",
  Minus: "-",
  ArrowLeft: "←",
  ArrowRight: "→",
  ArrowUp: "↑",
  ArrowDown: "↓",
  Enter: "↩",
  Backspace: "⌫",
}

function keyName(code: string): string {
  if (Object.hasOwn(keyNames, code)) return keyNames[code]
  if (code.startsWith("Key")) return code.slice(3)
  if (code.startsWith("Digit")) return code.slice(5)
  return code
}

export function chordLabel(chord: Chord, mac: boolean): string {
  const key = keyName(chord.code)
  if (mac)
    return `${chord.control ? "⌃" : ""}${chord.alt ? "⌥" : ""}${chord.shift ? "⇧" : ""}${chord.command ? "⌘" : ""}${key}`
  const parts = [
    chord.command || chord.control ? "Ctrl" : "",
    chord.alt ? "Alt" : "",
    chord.shift ? "Shift" : "",
    key,
  ]
  return parts.filter(Boolean).join("+")
}

const shortcutKeys: Readonly<Record<string, string>> = {
  Backquote: "`",
  Backslash: "\\",
  BracketLeft: "[",
  BracketRight: "]",
  Comma: ",",
  Equal: "=",
  Minus: "-",
  NumpadAdd: "Plus",
  NumpadEnter: "Enter",
  Period: ".",
  Quote: "'",
  Semicolon: ";",
  Slash: "/",
  Space: "Space",
}

export function chordShortcut(chord: Chord, mac: boolean): string {
  const key = Object.hasOwn(shortcutKeys, chord.code)
    ? shortcutKeys[chord.code]
    : chord.code.startsWith("Key")
      ? chord.code.slice(3)
      : chord.code.startsWith("Digit")
        ? chord.code.slice(5)
        : chord.code
  return [
    chord.control || (chord.command && !mac) ? "Control" : "",
    chord.alt ? "Alt" : "",
    chord.shift ? "Shift" : "",
    chord.command && mac ? "Meta" : "",
    key,
  ]
    .filter(Boolean)
    .join("+")
}

export function commandLabel(mac: boolean): string {
  return mac ? "⌘" : "Ctrl+"
}
