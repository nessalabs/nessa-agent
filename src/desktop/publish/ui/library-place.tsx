import type { ComponentProps, ReactNode } from "react"
import { useSidebarView } from "../../workspace/ui/chrome/sidebar-view"
import { lazySurface } from "../../lazy/lazy-surface"
import type { PageSettings } from "./page-settings"

const pageSettings = lazySurface<ComponentProps<typeof PageSettings>>(
  "Page settings",
  () => import("./page-settings").then((module) => ({ default: module.PageSettings })),
)

export function LibraryPlace({ children }: { children: ReactNode }) {
  const sidebar = useSidebarView()
  const { page, ...at } = sidebar?.state.library ?? {}
  return sidebar && page !== undefined ? (
    <pageSettings.Surface
      pageId={page}
      onArtifacts={() =>
        sidebar.dispatch({ type: "showLibrary", at: { tab: "artifacts" } })
      }
      onBack={() => sidebar.dispatch({ type: "showLibrary", at })}
    />
  ) : (
    children
  )
}
