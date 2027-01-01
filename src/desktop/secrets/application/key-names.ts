import type { Answered, SavedSecrets, SecretsGateway } from "../model/named-secrets"
import type { SecretRefusal } from "../model/secret-step"

export type Names = ReadonlySet<string>

export interface Watched<T> {
  readonly snapshot: () => T
  readonly subscribe: (listener: () => void) => () => void
}

export type KeyNames = Watched<Names>

export interface ChatKeys {
  readonly saved?: SavedSecrets
  readonly unread?: SecretRefusal
}

export type NamedSecretsGateway = SecretsGateway & {
  readonly names: KeyNames
  readonly known: () => SavedSecrets | undefined
  readonly chat: (sessionId: string) => Watched<ChatKeys>
  readonly look: (sessionId?: string) => void
}

interface Chat extends Watched<ChatKeys> {
  readonly hears: (told: Answered<SavedSecrets>, at: number) => void
  readonly look: () => void
}

const unknown: ChatKeys = {}

export function withKeyNames(gateway: SecretsGateway): NamedSecretsGateway {
  let names: Names = new Set()
  let known: SavedSecrets | undefined
  let asked = 0
  let listed = false
  let heard = 0
  let turned = 0
  const listeners = new Set<() => void>()
  const chats = new Map<string, Chat>()

  const learn = (saved: SavedSecrets, at: number) => {
    if (at < heard) return
    heard = at
    known = saved
    const now = new Set(saved.items.map(({ name }) => name))
    if (now.size === names.size && [...now].every((name) => names.has(name))) return
    names = now
    for (const listener of listeners) listener()
  }
  const list = async (sessionId?: string) => {
    listed = true
    const mine = ++asked
    const told = await gateway.list(sessionId)
    if (told.ok) learn(told.value, mine)
    if (sessionId !== undefined) chats.get(sessionId)?.hears(told, mine)
    return told
  }
  const change = async (
    answer: () => Promise<Answered<SavedSecrets>>,
    sessionId?: string,
  ) => {
    const mine = ++asked
    const told = await answer()
    turned++
    if (!told.ok) {
      for (const chat of chats.values()) chat.look()
      return told
    }
    if (asked === mine) {
      learn(told.value, mine)
      if (sessionId !== undefined) chats.get(sessionId)?.hears(told, mine)
    } else void list(sessionId)
    for (const [id, chat] of chats) if (id !== sessionId) chat.look()
    return told
  }

  const newChat = (sessionId: string): Chat => {
    let now = unknown
    let newest = 0
    const watching = new Set<() => void>()
    let looking: number | undefined
    const look = () => {
      if (watching.size === 0 || looking === turned) return
      const mine = (looking = turned)
      void list(sessionId).finally(() => {
        if (looking === mine) looking = undefined
      })
    }
    return {
      snapshot: () => now,
      look,
      hears: (told, at) => {
        if (at < newest) return
        newest = at
        now = told.ok ? { saved: told.value } : { ...now, unread: told.why }
        for (const listener of watching) listener()
      },
      subscribe: (listener) => {
        watching.add(listener)
        if (watching.size === 1) look()
        return () => void watching.delete(listener)
      },
    }
  }

  return {
    list,
    look: (sessionId) => {
      if (sessionId !== undefined) return chats.get(sessionId)?.look()
      turned++
      for (const chat of chats.values()) chat.look()
    },
    keep: (row, keepIn, sessionId) =>
      change(() => gateway.keep(row, keepIn, sessionId), sessionId),
    lend: (name, sessionId) => change(() => gateway.lend(name, sessionId), sessionId),
    replace: (name, value, sessionId) =>
      change(() => gateway.replace(name, value, sessionId), sessionId),
    revoke: (name, sessionId) => change(() => gateway.revoke(name, sessionId), sessionId),
    forget: (name) => change(() => gateway.forget(name)),
    known: () => known,
    names: {
      snapshot: () => names,
      subscribe: (listener) => {
        listeners.add(listener)
        if (!listed && heard === 0) void list()
        return () => void listeners.delete(listener)
      },
    },
    chat: (sessionId) => {
      const chat = chats.get(sessionId) ?? newChat(sessionId)
      chats.set(sessionId, chat)
      return chat
    },
  }
}
