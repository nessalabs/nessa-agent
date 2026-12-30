import { DesktopIcon } from "../icons"
import { AppFace } from "./app-face"
import { appGlyphOf } from "./app-glyphs"

export function AppIcon({
  appId,
  name,
  size = 16,
}: {
  appId: string
  name: string
  size?: number
}) {
  const glyph = appGlyphOf(appId)
  return glyph ? (
    <DesktopIcon name={glyph} data-app-glyph={appId} />
  ) : (
    <AppFace face={{ kind: "app", appId, name }} size={size} />
  )
}
