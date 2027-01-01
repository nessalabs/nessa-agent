import { useContext, useMemo } from "react"
import type { ProjectTool, ToolWay } from "@nessa/client/internal"
import { useFeatureSettings } from "../../app-mode"
import type { ToolsAt } from "../../tools/application/tool-choices"
import { ToolsContext, useToolsAt } from "../../tools/ui/tools-context"
import { gatewayChannelId } from "../adapters/gateway/gateway-views"
import { useWorkspaceSelector } from "../adapters/store/hooks"
import { selectChannel, selectSession } from "../adapters/store/selectors"
import { outputsAt } from "../application/workspace-state"
import { parseQualifiedId } from "../model/gateway-id"
import { channelOnGateway } from "../model/project-join"

function useChoicesAt(
  gatewayId: string | undefined,
  channelId: string | undefined,
): ToolsAt | undefined {
  const choices = useContext(ToolsContext)
  const isAdvanced = useFeatureSettings().mode === "advanced"
  return useMemo(() => {
    if (!choices || !isAdvanced || gatewayId === undefined) return undefined
    const project = channelId === undefined ? undefined : parseQualifiedId(channelId)
    return choices.at(gatewayId, project && gatewayChannelId(project.rawId))
  }, [choices, isAdvanced, gatewayId, channelId])
}

export function useToolsOfProject(channelId: string): ToolsAt | undefined {
  return useChoicesAt(parseQualifiedId(channelId).gatewayId, channelId)
}

export function useToolsOfChat(sessionId: string): ToolsAt | undefined {
  const project = useWorkspaceSelector(
    (state) => selectSession(state, sessionId)?.channelId,
  )
  const gatewayId = useWorkspaceSelector((state) => outputsAt(state.workspace, sessionId))
  const channelId = useWorkspaceSelector((state) => {
    const channel = project === undefined ? undefined : selectChannel(state, project)
    return channel && channelOnGateway(channel, gatewayId)
  })
  return useChoicesAt(project === undefined ? undefined : gatewayId, channelId)
}

export function useToolWay(sessionId: string, tool: ProjectTool): ToolWay {
  return useToolsAt(useToolsOfChat(sessionId))?.effective[tool] ?? "off"
}
