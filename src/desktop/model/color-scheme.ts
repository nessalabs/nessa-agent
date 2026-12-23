export const colorSchemeChoices = [
  { id: "system", label: "Match system" },
  { id: "light", label: "Light" },
  { id: "dark", label: "Dark" },
] as const

export type ColorSchemeChoice = (typeof colorSchemeChoices)[number]["id"]
export type ColorScheme = "light" | "dark"

export function parseColorSchemeChoice(value: unknown): ColorSchemeChoice {
  return colorSchemeChoices.find((choice) => choice.id === value)?.id ?? "dark"
}

export function colorSchemeInEffect(
  choice: ColorSchemeChoice,
  systemIsDark: boolean,
): ColorScheme {
  if (choice === "system") return systemIsDark ? "dark" : "light"
  return choice
}
