import { useContext, useMemo } from "react"
import type { ProjectTool, ToolWay } from "@nessa/client/internal"
import { useFeatureSettings } from "../../app-mode"
import type { ToolsAt } from "../../tools/application/tool-choices"
import { ToolsContext, useToolsAt } from "../../tools/ui/tools-context"
import { gatewayChannelId } from "../adapters/gateway/gateway-views"
import { useWorkspaceSelector } from "../adapters/store/hooks"
import { selectSession } from "../adapters/store/selectors"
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
    useWorkspaceSelector((state) => selectSession(state, sessionId)?.channelId),
  )
}

export function useToolWay(sessionId: string, tool: ProjectTool): ToolWay {
  return useToolsAt(useToolsOfChat(sessionId))?.effective[tool] ?? "off"
}
