import { createContext, useContext, type ReactNode } from "react"
import type { AppViewEntry, ShownPlace } from "../model/app-view"

export interface ShownApp {
  readonly appId: string
  readonly view?: string
  readonly place: ShownPlace
  readonly at?: string
  readonly tab?: string
  readonly sessionId?: string
  readonly onPressed?: () => void
  readonly onOpened?: () => void
}

export type AppContentRenderer = (shown: ShownApp) => ReactNode

export const AppContent = createContext<AppContentRenderer | null>(null)
export const PaneViews = createContext<readonly AppViewEntry[]>([])

export function useAppContent(): AppContentRenderer | null {
  return useContext(AppContent)
}

export function usePaneViews(): readonly AppViewEntry[] {
  return useContext(PaneViews)
}
