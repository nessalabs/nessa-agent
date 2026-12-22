import { createContext } from "react"
import type { TabAsk, TabKind } from "../model/app-tabs"

export interface AppTabs {
  readonly drawn: boolean
  readonly open: (asked: {
    readonly appId: string
    readonly tab: TabAsk
    readonly opens: readonly TabKind[]
    readonly inView: "home" | "pane" | null
  }) => boolean
  readonly forget: (appId: string) => void
}

export const noAppTabs: AppTabs = { drawn: false, open: () => false, forget: () => {} }

export const AppTabsContext = createContext<AppTabs>(noAppTabs)
