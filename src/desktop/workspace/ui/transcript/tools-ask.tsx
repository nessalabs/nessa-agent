import type { ProjectTool } from "@nessa/client/internal"
import type { AgentView, ToolsAsk } from "../../../../conversation"
import { ToolsAskCard } from "../../../tools/ui/tools-ask-card"
import { openView } from "../../adapters/store/commands"
import { useWorkspaceDispatch } from "../../adapters/store/hooks"
import { databaseView, keysView, requestsView, servicesView } from "../../model/companion"
import { useOwnFolderHere } from "../use-keys-here"
import { useToolsOfChat } from "../use-tools-here"

const pages: Record<ProjectTool, string> = {
  services: servicesView,
  keys: keysView,
  database: databaseView,
  api: requestsView,
}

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
        companion: { appId: null, view: pages[tool] },
      }),
    )
  }
  return <ToolsAskCard view={view} at={at} disabled={disabled} onAdded={open} />
}
