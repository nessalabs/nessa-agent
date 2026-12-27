import { createContext } from "react"
import type { AppTabAsked, TabKind, TabOutcome } from "../model/app-tabs"

export interface AppTabs {
  readonly drawn: boolean
  readonly open: (
    asked: () => AppTabAsked,
    settled: (outcome: TabOutcome) => void,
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
