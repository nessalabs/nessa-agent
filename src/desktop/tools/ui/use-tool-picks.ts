import { useRef, useState } from "react"
import type { ProjectTool, ProjectTools, ToolWay } from "@nessa/client/internal"
import type { ToolsAt } from "../application/tool-choices"
import { useToolsAt } from "./tools-context"

type Picks = Partial<
  Record<ProjectTool, { readonly seq: number; readonly way: ToolWay | undefined }>
>

export interface ToolPicks {
  readonly tools: ProjectTools | undefined
  readonly wayOf: (tool: ProjectTool) => ToolWay | undefined
  readonly pick: (tool: ProjectTool, way: ToolWay | undefined) => void
  readonly isUnkept: boolean
}

export function useToolPicks(at: ToolsAt | undefined): ToolPicks {
  const tools = useToolsAt(at)
  const [picks, setPicks] = useState<Picks>({})
  const [isUnkept, setIsUnkept] = useState(false)
  const latest = useRef<Partial<Record<ProjectTool, number>>>({})
  const count = useRef(0)
  const settle = (tool: ProjectTool, seq: number) =>
    setPicks((now) => (now[tool]?.seq === seq ? { ...now, [tool]: undefined } : now))
  return {
    tools,
    isUnkept,
    wayOf: (tool) => {
      const picked = picks[tool]
      return picked ? picked.way : tools?.project?.[tool]
    },
    pick: (tool, way) => {
      if (!at) return
      const seq = (count.current += 1)
      latest.current[tool] = seq
      setIsUnkept(false)
      setPicks((now) => ({ ...now, [tool]: { seq, way } }))
      void at
        .choose(tool, way)
        .catch(async () => {
          if (latest.current[tool] === seq) setIsUnkept(true)
          await at.read().catch(() => undefined)
        })
        .then(() => settle(tool, seq))
    },
  }
}
