import { useContext, useMemo } from "react"
import type { ProjectTool, ToolWay } from "@nessa/client/internal"
import { useFeatureSettings } from "../../app-mode"
import type { ToolsAt } from "../../tools/application/tool-choices"
import { ToolsContext, useToolsAt } from "../../tools/ui/tools-context"
import { gatewayChannelId } from "../adapters/gateway/gateway-views"
import { useWorkspaceSelector } from "../adapters/store/hooks"
import { selectSession } from "../adapters/store/selectors"
import { startsIn } from "../application/workspace-state"
import { parseQualifiedId } from "../model/gateway-id"

export function useToolsOfProject(channelId: string | undefined): ToolsAt | undefined {
  const choices = useContext(ToolsContext)
  const isAdvanced = useFeatureSettings().mode === "advanced"
  return useMemo(() => {
    if (!choices || !isAdvanced || channelId === undefined) return undefined
    const { gatewayId, rawId } = parseQualifiedId(channelId)
    return choices.at(gatewayId, gatewayChannelId(rawId))
  }, [choices, isAdvanced, channelId])
}

export function useToolsOfChat(sessionId: string): ToolsAt | undefined {
  return useToolsOfProject(
    useWorkspaceSelector((state) => {
      const project = selectSession(state, sessionId)?.channelId
      return project === undefined
        ? undefined
        : startsIn(state.workspace, project, sessionId)
    }),
  )
}

export function useToolWay(sessionId: string, tool: ProjectTool): ToolWay {
  return useToolsAt(useToolsOfChat(sessionId))?.effective[tool] ?? "off"
}
