import { createContext } from "react"
import type { PaneKey } from "../../../split-panes/model/pane-layout"

export interface PaneParking {
  readonly shortcut: string
  readonly offers: (pane: PaneKey) => boolean
  readonly park: (pane: PaneKey) => void
}

export const PaneParkingContext = createContext<PaneParking | null>(null)
