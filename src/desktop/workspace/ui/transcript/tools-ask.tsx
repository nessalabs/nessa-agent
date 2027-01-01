import type { ProjectTool } from "@nessa/client/internal"
import type { AgentView, ToolsAsk } from "../../../../conversation"
import { ToolsAskCard } from "../../../tools/ui/tools-ask-card"
import { openView } from "../../adapters/store/commands"
import { useWorkspaceDispatch } from "../../adapters/store/hooks"
import { toolViews } from "../../model/companion"
import { useOwnFolderHere } from "../use-keys-here"
import { useToolsOfChat } from "../use-tools-here"

export function ToolsAskHere({
  view,
  sessionId,
  disabled,
}: {
  view: AgentView & { tools: ToolsAsk }
  sessionId: string
  disabled: boolean
}) {
  const dispatch = useWorkspaceDispatch()
  const at = useToolsOfChat(sessionId)
  const worksHere = useOwnFolderHere(sessionId)
  const open = (tool: ProjectTool) => {
    if (!worksHere) return
    void dispatch(
      openView({
        kind: "companion",
        sessionId,
        companion: { appId: null, view: toolViews[tool] },
      }),
    )
  }
  return <ToolsAskCard view={view} at={at} disabled={disabled} onAdded={open} />
}
