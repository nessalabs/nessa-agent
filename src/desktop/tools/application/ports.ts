import type { ProjectTool, ProjectTools, ToolWay } from "@nessa/client/internal"

export interface ToolsPlace {
  readonly gatewayId: string
  readonly projectId?: string
}

export interface ToolsAnswer {
  readonly viewId: string
  readonly tools: readonly ProjectTool[]
}

export interface ToolsSource {
  read(place: ToolsPlace): Promise<ProjectTools>
  choose(
    place: ToolsPlace,
    tool: ProjectTool,
    way: ToolWay | undefined,
  ): Promise<ProjectTools>
  letSuggest(gatewayId: string, on: boolean): Promise<ProjectTools>
  answer(place: Required<ToolsPlace>, answer: ToolsAnswer): Promise<ProjectTools>
}
