import { createContext } from "react"
import type { DrawPictures, SimulatorsSource } from "../application/ports"

export interface SimulatorsHere {
  readonly source: SimulatorsSource
  readonly draw: DrawPictures
}

export const SimulatorsContext = createContext<SimulatorsHere | undefined>(undefined)
