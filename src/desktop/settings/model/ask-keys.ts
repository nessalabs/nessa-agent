export const askKeysOptions = [
  { id: "control-option", label: "⌃ Control + ⌥ Option" },
  { id: "option-command", label: "⌥ Option + ⌘ Command" },
  { id: "control-command", label: "⌃ Control + ⌘ Command" },
  { id: "control-shift", label: "⌃ Control + ⇧ Shift" },
  { id: "option-shift", label: "⌥ Option + ⇧ Shift" },
  { id: "off", label: "Off" },
] as const

export type AskKeys = (typeof askKeysOptions)[number]["id"]

export function askKeysOf(name: string | null): AskKeys | undefined {
  return askKeysOptions.find(({ id }) => id === name)?.id
}
