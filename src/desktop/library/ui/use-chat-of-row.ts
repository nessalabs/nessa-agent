import { useCallback } from "react"
import { selectChatNamed } from "../../workspace/adapters/store/selectors"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { sessionOf, type LibraryRow } from "../model/library-row"

export function useChatOfRow() {
  const chatNamed = useWorkspaceSelector(selectChatNamed)
  return useCallback(
    (row: Pick<LibraryRow, "gatewayId" | "conversationId">) => {
      const id = sessionOf(row)
      return id === undefined ? undefined : chatNamed(id)
    },
    [chatNamed],
  )
}
