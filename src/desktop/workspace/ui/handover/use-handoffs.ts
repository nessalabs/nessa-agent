import { useMemo } from "react"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectHandoverDesk } from "../../adapters/store/selectors"
import { handoffsRow } from "../../model/handover"
import { useSidebarView } from "../chrome/sidebar-view"

export function useHandoffs() {
  const { asks, chats } = useWorkspaceSelector(selectHandoverDesk)
  const isOpen = useSidebarView()?.state.view === "handoffs"
  return useMemo(() => handoffsRow(asks, chats, isOpen), [asks, chats, isOpen])
}
