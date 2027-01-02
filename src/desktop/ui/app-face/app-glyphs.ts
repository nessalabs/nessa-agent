import type { DesktopIconRole } from "../icons"

const appGlyphs: Readonly<Record<string, DesktopIconRole>> = {
  "student-workspace": "studentWorkspace",
  experiments: "experiments",
  imessage: "textMessages",
}

export function appGlyphOf(appId: string): DesktopIconRole | undefined {
  return Object.hasOwn(appGlyphs, appId) ? appGlyphs[appId] : undefined
}
