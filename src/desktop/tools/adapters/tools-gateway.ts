import type { ClientGroups } from "@nessa/client/internal"
import type { ToolsSource } from "../application/ports"

export type ToolsClient = Pick<ClientGroups, "projects">

const named = (projectId: string | undefined) =>
  projectId === undefined ? {} : { projectId }

export function gatewayTools(
  connected: (gatewayId: string) => Promise<ToolsClient>,
): ToolsSource {
  const at = async (gatewayId: string) => (await connected(gatewayId)).projects
  return {
    read: async ({ gatewayId, projectId }) =>
      (await at(gatewayId)).getProjectTool(named(projectId)),
    choose: async ({ gatewayId, projectId }, tool, way) =>
      (await at(gatewayId)).setProjectTool({
        ...named(projectId),
        tool,
        way: way ?? "default",
      }),
    letSuggest: async (gatewayId, on) =>
      (await at(gatewayId)).setProjectToolSuggestions({ on }),
    answer: async ({ gatewayId, projectId }, { viewId, tools }) =>
      (await at(gatewayId)).answerProjectToolSuggestion({
        projectId,
        viewId,
        tools: [...tools],
      }),
  }
}
