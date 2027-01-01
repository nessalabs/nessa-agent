import type { ProjectTool, ProjectTools, ToolWay } from "@nessa/client/internal"
import type { ToolsAnswer, ToolsPlace, ToolsSource } from "./ports"

export interface ToolsAt {
  readonly snapshot: () => ProjectTools | undefined
  readonly subscribe: (listener: () => void) => () => void
  readonly read: () => Promise<ProjectTools>
  readonly choose: (tool: ProjectTool, way: ToolWay | undefined) => Promise<ProjectTools>
  readonly answer: (answer: ToolsAnswer) => Promise<ProjectTools>
}

export interface ToolChoices {
  readonly at: (gatewayId: string, projectId?: string) => ToolsAt
  readonly letSuggest: (gatewayId: string, on: boolean) => Promise<ProjectTools>
}

interface Kept {
  readonly place: ToolsPlace
  readonly at: ToolsAt
  readonly isWatched: () => boolean
}

const unheard = () => {}

export function toolChoices(
  source: ToolsSource,
  onAttention: (gatewayId: string, run: () => void) => () => void,
): ToolChoices {
  const places = new Map<string, Map<string, Kept>>()
  const last = new Map<string, Promise<unknown>>()

  const inTurn = (gatewayId: string, ask: () => Promise<ProjectTools>) => {
    const before = last.get(gatewayId) ?? Promise.resolve()
    const answer = before.then(ask, ask)
    last.set(gatewayId, answer)
    return answer
  }

  const watched = (gatewayId: string) =>
    [...(places.get(gatewayId)?.values() ?? [])].filter((kept) => kept.isWatched())

  const readOthers = (gatewayId: string, but: ToolsPlace | undefined) => {
    for (const { place, at } of watched(gatewayId))
      if (place !== but) at.read().catch(unheard)
  }

  const newPlace = (place: ToolsPlace): Kept => {
    const { gatewayId, projectId } = place
    const watching = new Set<() => void>()
    let stopAttention: (() => void) | undefined
    let known: ProjectTools | undefined
    let waiting: Promise<ProjectTools> | undefined

    const tell = (tools: ProjectTools) => {
      known = tools
      for (const listener of [...watching]) listener()
    }
    const ask = (asks: () => Promise<ProjectTools>) =>
      inTurn(gatewayId, async () => {
        const tools = await asks()
        tell(tools)
        return tools
      })
    const read = () =>
      (waiting ??= ask(() => {
        waiting = undefined
        return source.read(place)
      }))
    const at: ToolsAt = {
      snapshot: () => known,
      read,
      choose: async (tool, way) => {
        const tools = await ask(() => source.choose(place, tool, way))
        if (projectId === undefined) readOthers(gatewayId, place)
        return tools
      },
      answer: (answer) =>
        projectId === undefined
          ? Promise.reject(new Error("Only a project is asked."))
          : ask(() => source.answer({ gatewayId, projectId }, answer)),
      subscribe: (listener) => {
        watching.add(listener)
        if (watching.size === 1) {
          const look = () => void read().catch(unheard)
          stopAttention = onAttention(gatewayId, look)
          look()
        }
        return () => {
          watching.delete(listener)
          if (watching.size > 0) return
          stopAttention?.()
          stopAttention = undefined
        }
      },
    }
    return { place, at, isWatched: () => watching.size > 0 }
  }

  return {
    at: (gatewayId, projectId) => {
      const here = places.get(gatewayId) ?? new Map<string, Kept>()
      places.set(gatewayId, here)
      const key = projectId ?? ""
      const kept =
        here.get(key) ??
        newPlace(projectId === undefined ? { gatewayId } : { gatewayId, projectId })
      here.set(key, kept)
      return kept.at
    },
    letSuggest: async (gatewayId, on) => {
      const tools = await inTurn(gatewayId, () => source.letSuggest(gatewayId, on))
      readOthers(gatewayId, undefined)
      return tools
    },
  }
}
