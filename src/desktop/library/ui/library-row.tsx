import { SidebarRow } from "../../workspace/ui/source-list/sidebar-row"
import { useSidebarView } from "../../workspace/ui/chrome/sidebar-view"
import { pageNames } from "../../workspace/model/sidebar-view"

export function LibraryRow() {
  const sidebar = useSidebarView()
  if (!sidebar) return null
  const open = sidebar.state.view === "library"
  return (
    <SidebarRow
      className="library-entry"
      icon="library"
      label={pageNames.library}
      active={open}
      current={open}
      onClick={() => sidebar.dispatch({ type: "showLibrary" })}
    />
  )
}
