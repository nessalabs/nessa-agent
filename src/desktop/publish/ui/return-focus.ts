import { createContext } from "react"

export const ReturnFocus = createContext<(() => void) | undefined>(undefined)
