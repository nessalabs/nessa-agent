import type { Answered, SavedSecrets, SecretsGateway } from "../model/named-secrets"

export type Names = ReadonlySet<string>

export interface KeyNames {
  readonly snapshot: () => Names
  readonly subscribe: (listener: () => void) => () => void
}

export type NamedSecretsGateway = SecretsGateway & { readonly names: KeyNames }

export function withKeyNames(gateway: SecretsGateway): NamedSecretsGateway {
  let names: Names = new Set()
  let asked = 0
  let heard = 0
  const listeners = new Set<() => void>()
  const hear = async (answer: () => Promise<Answered<SavedSecrets>>) => {
    const mine = ++asked
    const told = await answer()
    if (!told.ok || mine < heard) return told
    heard = mine
    const now = new Set(told.value.items.map(({ name }) => name))
    if (now.size === names.size && [...now].every((name) => names.has(name))) return told
    names = now
    for (const listener of listeners) listener()
    return told
  }
  const list = () => hear(() => gateway.list())
  return {
    list,
    keep: (row, keepIn, sessionId) => hear(() => gateway.keep(row, keepIn, sessionId)),
    lend: (name, sessionId) => hear(() => gateway.lend(name, sessionId)),
    forget: (name) => hear(() => gateway.forget(name)),
    names: {
      snapshot: () => names,
      subscribe: (listener) => {
        listeners.add(listener)
        if (asked === 0) void list()
        return () => void listeners.delete(listener)
      },
    },
  }
}
