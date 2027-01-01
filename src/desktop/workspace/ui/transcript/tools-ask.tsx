import type { ProjectTool } from "@nessa/client/internal"
import type { AgentView, ToolsAsk } from "../../../../conversation"
import { ToolsAskCard } from "../../../tools/ui/tools-ask-card"
import { openView } from "../../adapters/store/commands"
import { useWorkspaceStore } from "../../adapters/store/hooks"
import { samePlace, workspacePlace } from "../../adapters/store/window-places"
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
  const store = useWorkspaceStore()
  const at = useToolsOfChat(sessionId)
  const worksHere = useOwnFolderHere(sessionId)
  const opening = () => {
    const before = store.getState()
    return (tool: ProjectTool) => {
      const now = store.getState()
      const isWhereItWas =
        samePlace(workspacePlace(before), workspacePlace(now)) &&
        before.workspace.chatDetails.view === now.workspace.chatDetails.view
      if (!worksHere || !isWhereItWas) return
      void store.dispatch(
        openView({
          kind: "companion",
          sessionId,
          companion: { appId: null, view: toolViews[tool] },
        }),
      )
    }
  }
  return <ToolsAskCard view={view} at={at} disabled={disabled} onAdding={opening} />
}
