import {
  createContext,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useSyncExternalStore,
  type ReactNode,
} from "react"
import { useVaultSettled } from "../../../vault"
import {
  withKeyNames,
  type ChatKeys,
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
  const settled = useVaultSettled()
  const seen = useRef(settled)
  useEffect(() => {
    if (seen.current === settled) return
    seen.current = settled
    named.look()
  }, [named, settled])
  return <SecretsContext value={named}>{children}</SecretsContext>
}

const noKeys: ChatKeys = {}
const unknown = () => noKeys

export function useChatKeys(sessionId: string | undefined): ChatKeys {
  const gateway = useContext(SecretsContext)
  const chat = useMemo(
    () => (sessionId === undefined ? undefined : gateway?.chat(sessionId)),
    [gateway, sessionId],
  )
  return useSyncExternalStore(chat?.subscribe ?? quiet, chat?.snapshot ?? unknown)
}

const quiet = () => () => {}
const noNames: Names = new Set()
const none = () => noNames

export function useKeyNames(): Names {
  const names = useContext(SecretsContext)?.names
  return useSyncExternalStore(names?.subscribe ?? quiet, names?.snapshot ?? none)
}
