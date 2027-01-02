import type { ProjectTools, ToolSuggestion, ToolWayChoices } from "@nessa/client/internal"
import type { ToolsPlace, ToolsSource } from "../application/ports"

interface Project {
  ways: ToolWayChoices
  suggestion?: ToolSuggestion
}

export const sampleToolsAsk = {
  viewId: "0123456789abcdef0123456789abcdef",
  state: "open",
  tools: ["services", "database"],
} satisfies ToolSuggestion

export function sampleTools(
  suggested: Readonly<Record<string, ToolSuggestion>> = {},
  ways: ToolWayChoices = {},
): ToolsSource {
  let usual = ways
  let suggestions = true
  const projects = new Map<string, Project>(
    Object.entries(suggested).map(([id, suggestion]) => [id, { ways: {}, suggestion }]),
  )
  const told = ({ projectId }: Partial<ToolsPlace>): ProjectTools => {
    const project = projectId === undefined ? undefined : projects.get(projectId)
    const all = { ...usual, ...project?.ways }
    return {
      usual,
      effective: {
        services: all.services ?? "helps",
        keys: all.keys ?? "helps",
        database: all.database ?? "helps",
        api: all.api ?? "helps",
      },
      suggestions,
      ...(projectId === undefined ? {} : { projectId, project: project?.ways ?? {} }),
      ...(project?.suggestion ? { suggestion: project.suggestion } : {}),
    }
  }
  return {
    read: async (place) => told(place),
    choose: async (place, tool, way) => {
      const { projectId } = place
      const now = projectId === undefined ? usual : (projects.get(projectId)?.ways ?? {})
      const { [tool]: _before, ...others } = now
      const next = way === undefined ? others : { ...others, [tool]: way }
      if (projectId === undefined) usual = next
      else projects.set(projectId, { ...projects.get(projectId), ways: next })
      return told(place)
    },
    letSuggest: async (_gatewayId, on) => {
      suggestions = on
      return told({})
    },
    answer: async (place, { viewId, tools }) => {
      const project = projects.get(place.projectId)
      if (project?.suggestion?.viewId !== viewId || project.suggestion.state !== "open")
        throw new Error("This card was answered.")
      projects.set(place.projectId, {
        ways: {
          ...project.ways,
          ...Object.fromEntries(tools.map((tool) => [tool, "always"])),
        },
        suggestion: {
          viewId,
          state: tools.length > 0 ? "added" : "not_now",
          tools: tools.length > 0 ? [...tools] : project.suggestion.tools,
        },
      })
      return told(place)
    },
  }
}
