import { pageNames } from "../../workspace/model/sidebar-view"
import { useSidebarView } from "../../workspace/ui/chrome/sidebar-view"
import { useHandoffs } from "../../workspace/ui/handover/use-handoffs"
import { SidebarRow } from "../../workspace/ui/source-list/sidebar-row"

export function HandoffsRow() {
  const sidebar = useSidebarView()
  const { isShown, waiting } = useHandoffs(undefined)
  if (!sidebar) return null
  const isOpen = sidebar.state.view === "handoffs"
  if (!isShown && !isOpen) return null
  return (
    <SidebarRow
      icon="handOff"
      label={pageNames.handoffs}
      active={isOpen}
      current={isOpen}
      badge={waiting || undefined}
      badgeTone="needs"
      badgeLabel={`${waiting} ${waiting === 1 ? "waits" : "wait"} on you`}
      onClick={() => sidebar.dispatch({ type: "showHandoffs" })}
    />
  )
}
