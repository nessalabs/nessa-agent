import {
  createContext,
  useContext,
  useMemo,
  useSyncExternalStore,
  type ReactNode,
} from "react"
import {
  withKeyNames,
  type NamedSecretsGateway,
  type Names,
} from "../application/key-names"
import type { SecretsGateway } from "../model/named-secrets"

export const SecretsContext = createContext<NamedSecretsGateway | undefined>(undefined)

export function SecretsProvider({
  value,
  children,
}: {
  value: SecretsGateway
  children: ReactNode
}) {
  const named = useMemo(() => withKeyNames(value), [value])
  return <SecretsContext value={named}>{children}</SecretsContext>
}

const quiet = () => () => {}
const noNames: Names = new Set()
const none = () => noNames

export function useKeyNames(): Names {
  const names = useContext(SecretsContext)?.names
  return useSyncExternalStore(names?.subscribe ?? quiet, names?.snapshot ?? none)
}
