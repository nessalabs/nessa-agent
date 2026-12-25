import { lazySurface } from "../lazy/lazy-surface"

export const composerEditorSurface = lazySurface(
  "Message editor",
  () => import("./composer-editor"),
)
