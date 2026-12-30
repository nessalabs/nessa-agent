import { createContext } from "react"
import type { ServicesSource } from "../application/ports"

export const ServicesContext = createContext<ServicesSource | undefined>(undefined)
