import { createContext } from "react"
import type { MachineFoldersSource } from "../application/ports"

export const MachineFoldersContext = createContext<MachineFoldersSource | undefined>(
  undefined,
)
