import { createContext } from "react"
import type { TabAsk, TabKind } from "../model/app-tabs"

export interface AppTabAsked {
  readonly appId: string
  readonly tab: TabAsk
  readonly opens: readonly TabKind[]
  readonly inView: "home" | "pane" | null
}

export interface AppTabs {
  readonly drawn: boolean
  readonly open: (
    asked: () => AppTabAsked,
    settled: (opened: boolean) => void,
  ) => () => void
  readonly forget: (appId: string) => void
}

export const noAppTabs: AppTabs = {
  drawn: false,
  open: () => () => {},
  forget: () => {},
}

export const AppTabsContext = createContext<AppTabs>(noAppTabs)
