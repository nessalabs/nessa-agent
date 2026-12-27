export const desktopThemes = [
  { id: "graphite", label: "Graphite" },
  { id: "ocean", label: "Ocean" },
  { id: "ember", label: "Ember" },
  { id: "dusk", label: "Dusk" },
] as const

export type DesktopThemeId = (typeof desktopThemes)[number]["id"]

export const defaultDesktopTheme: DesktopThemeId = "graphite"

export function parseDesktopTheme(value: unknown): DesktopThemeId {
  return desktopThemes.find((theme) => theme.id === value)?.id ?? defaultDesktopTheme
}
