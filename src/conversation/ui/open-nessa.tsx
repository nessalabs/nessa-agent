import { createContext } from "react"

export const OpenNessa = createContext<(() => void) | undefined>(undefined)
