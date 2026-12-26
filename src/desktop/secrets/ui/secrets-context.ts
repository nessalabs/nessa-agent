import { createContext } from "react"
import type { SecretsGateway } from "../model/named-secrets"

export const SecretsContext = createContext<SecretsGateway | undefined>(undefined)
export const SecretsProvider = SecretsContext.Provider
