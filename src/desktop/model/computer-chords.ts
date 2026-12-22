import type { Chord } from "./keyboard"

export interface ComputerChord {
  readonly name: string
  readonly chord: Chord
}

const key = (code: string, name: string, more: Partial<Chord>): ComputerChord => ({
  name,
  chord: { code, command: true, ...more },
})

const onMac: readonly ComputerChord[] = [
  key("KeyZ", "Redo", { shift: true }),
  key("KeyV", "Paste and Match Style", { shift: true }),
  key("KeyV", "Paste and Match Style", { shift: true, alt: true }),
  key("KeyQ", "Log Out", { shift: true }),
  key("KeyQ", "Log Out", { shift: true, alt: true }),
  key("KeyW", "Close Window", { shift: true }),
  key("KeyH", "Hide Others", { alt: true }),
  key("KeyD", "Show or hide the Dock", { alt: true }),
  key("Digit3", "Screenshot", { shift: true }),
  key("Digit4", "Screenshot", { shift: true }),
  key("Digit5", "Screenshot", { shift: true }),
]

const elsewhere: readonly ComputerChord[] = [
  key("KeyZ", "Redo", { shift: true }),
  key("KeyV", "Paste as plain text", { shift: true }),
  key("KeyC", "Copy in a terminal", { shift: true }),
]

export function computerChords(mac: boolean): readonly ComputerChord[] {
  return mac ? onMac : elsewhere
}
