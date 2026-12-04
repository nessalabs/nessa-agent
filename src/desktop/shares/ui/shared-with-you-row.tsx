import { SidebarRow, useSidebarView } from "../../workspace"
import { receivedWork } from "../model/shares"
import { useReceivedShares } from "./shares-context"

/**
 * The Tasks sidebar's Shared with you row: there only while something is
 * shared with the person, with how many things are.
 */
export function SharedWithYouRow() {
  const sidebar = useSidebarView()
  const { read } = useReceivedShares()
  if (!sidebar || read.kind !== "read") return null
  const rows = receivedWork(read.value)
  if (rows.length === 0 && !read.value.more) return null
  const open = sidebar.state.view === "shared"
  return (
    <SidebarRow
      className="shared-with-you-entry"
      icon="share"
      label="Shared with you"
      active={open}
      current={open}
      badge={rows.length}
      badgeLabel={`${rows.length} shared with you`}
      onClick={() => sidebar.dispatch({ type: "showShared", issue: null })}
    />
  )
}
