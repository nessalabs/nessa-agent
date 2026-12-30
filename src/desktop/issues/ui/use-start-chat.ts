import { useCallback } from "react"
import { useRaiseFailure, useResolveFailure } from "../../toasts"
import type { WorkspaceCommand } from "../../workspace/adapters/store/commands"
import { useWorkspaceDispatch } from "../../workspace/adapters/store/hooks"
import type { ChatStart } from "../adapters/store/project-tabs-commands"

const key = "chat-not-started"

export function useStartChat(): (start: WorkspaceCommand<Promise<ChatStart>>) => void {
  const dispatch = useWorkspaceDispatch()
  const raise = useRaiseFailure()
  const resolve = useResolveFailure()
  return useCallback(
    (start) => {
      resolve(key)
      void dispatch(start).then((outcome) => {
        if (outcome === "started") resolve(key)
        if (outcome === "unlisted")
          raise({
            key,
            title: "Couldn’t start the chat",
            body: "Nessa couldn’t find its project. Try again in a moment.",
          })
      })
    },
    [dispatch, raise, resolve],
  )
}
