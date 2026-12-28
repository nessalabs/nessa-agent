import { useEffect, useState } from "react"

export interface StoredPreference<T> {
  usePreference(): readonly [T, (next: T) => void]
  current(): T
  choose(next: T): void
  follow(listener: (value: T) => void): () => void
}

export function storedPreference<T>({
  key,
  parse,
  serialize = String,
  storage = () => window.localStorage,
}: {
  key: string
  event?: string
  parse: (stored: unknown) => T
  serialize?: (value: T) => string
  storage?: () => Pick<Storage, "getItem" | "setItem">
}): StoredPreference<T> {
  const listeners = new Set<(value: T) => void>()
  const read = (): T => {
    try {
      return parse(storage().getItem(key))
    } catch {
      return parse(null)
    }
  }
  let unkept: { readonly value: T } | undefined
  const current = (): T => (unkept ? unkept.value : read())
  if (typeof window !== "undefined")
    window.addEventListener("storage", (change) => {
      if (change.key === null || change.key === key) unkept = undefined
    })

  const choose = (next: T) => {
    const stored = serialize(next)
    const parsed = parse(stored)
    try {
      storage().setItem(key, stored)
      unkept = undefined
    } catch {
      unkept = { value: parsed }
    }
    for (const listener of [...listeners]) {
      listener(parsed)
    }
  }

  const follow = (listener: (value: T) => void) => {
    listeners.add(listener)
    const heard = (change: StorageEvent) => {
      if (change.key !== null && change.key !== key) return
      listener(read())
    }
    window.addEventListener("storage", heard)
    return () => {
      listeners.delete(listener)
      window.removeEventListener("storage", heard)
    }
  }

  function usePreference() {
    const [value, setValue] = useState<T>(current)
    useEffect(() => follow(setValue), [])
    return [value, choose] as const
  }

  return { usePreference, current, choose, follow }
}
