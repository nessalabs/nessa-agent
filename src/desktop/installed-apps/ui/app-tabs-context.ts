import { createContext } from "react"
import type { TabAsk, TabKind } from "../model/app-tabs"

export interface AppTabAsked {
  readonly appId: string
  readonly tab: TabAsk
  readonly inView: "home" | "pane" | null
}

export interface AppTabs {
  readonly drawn: boolean
  readonly open: (
    asked: () => AppTabAsked,
    settled: (opened: boolean) => void,
  ) => () => void
  readonly answered: (appId: string, opens: readonly TabKind[]) => void
  readonly forget: (appId: string) => void
}

export const noAppTabs: AppTabs = {
  drawn: false,
  open: () => () => {},
  answered: () => {},
  forget: () => {},
}

export const AppTabsContext = createContext<AppTabs>(noAppTabs)
