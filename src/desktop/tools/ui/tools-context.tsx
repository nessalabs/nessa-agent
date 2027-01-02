import { createContext, useSyncExternalStore } from "react"
import type { ProjectTools } from "@nessa/client/internal"
import type { ToolChoices, ToolsAt } from "../application/tool-choices"

export const ToolsContext = createContext<ToolChoices | undefined>(undefined)

const unwatched = () => () => {}
const nothing = () => undefined

export function useToolsAt(at: ToolsAt | undefined): ProjectTools | undefined {
  return useSyncExternalStore(at?.subscribe ?? unwatched, at?.snapshot ?? nothing)
}
