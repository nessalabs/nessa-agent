import type { ReactNode } from "react"
import { useSidebarView } from "../../workspace/ui/chrome/sidebar-view"
import { PageSettings } from "./page-settings"

export function LibraryPlace({ children }: { children: ReactNode }) {
  const sidebar = useSidebarView()
  const page = sidebar?.state.page
  return sidebar && page !== undefined ? (
    <PageSettings
      pageId={page}
      onBack={() => sidebar.dispatch({ type: "showLibrary" })}
    />
  ) : (
    children
  )
}
