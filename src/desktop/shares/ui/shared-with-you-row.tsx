import { SidebarRow, useSidebarView } from "../../workspace"
import { reachedMore, reachedWork } from "../model/reached"
import { receivedWork } from "../model/shares"
import { useReachedShares, useReceivedShares } from "./shares-context"

/**
 * The Tasks sidebar's Shared with you row: there only while something is
 * shared with the person, with how many things are.
 */
export function SharedWithYouRow() {
  const sidebar = useSidebarView()
  const { read } = useReceivedShares()
  const reachedNow = useReachedShares()
  const reached = reachedWork(reachedNow).length
  if (!sidebar || (read.kind !== "read" && reached === 0)) return null
  const own = read.kind === "read" ? receivedWork(read.value) : []
  const count = own.length + reached
  if (
    count === 0 &&
    !(read.kind === "read" && read.value.more) &&
    !reachedMore(reachedNow)
  )
    return null
  const open = sidebar.state.view === "shared"
  return (
    <SidebarRow
      className="shared-with-you-entry"
      icon="share"
      label="Shared with you"
      active={open}
      current={open}
      badge={count}
      badgeLabel={`${count} shared with you`}
      onClick={() => sidebar.dispatch({ type: "showShared", open: null })}
    />
  )
}
