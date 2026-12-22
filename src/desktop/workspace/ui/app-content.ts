import { createContext, useContext, type ReactNode } from "react"
import type { AppViewEntry, AppViewPlace } from "../model/app-view"

export interface ShownApp {
  readonly appId: string
  readonly view?: string
  readonly place: AppViewPlace
  readonly onPressed?: () => void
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
