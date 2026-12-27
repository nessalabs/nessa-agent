import { useEffect, useState } from "react"

export interface StoredPreference<T> {
  usePreference(): readonly [T, (next: T) => void]
  current(): T
  choose(next: T): void
  follow(listener: (value: T) => void): () => void
}

export function storedPreference<T>({
  key,
  event,
  parse,
  serialize = String,
  storage = () => window.localStorage,
}: {
  key: string
  event: string
  parse: (stored: unknown) => T
  serialize?: (value: T) => string
  storage?: () => Pick<Storage, "getItem" | "setItem">
}): StoredPreference<T> {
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
    try {
      storage().setItem(key, stored)
      unkept = undefined
    } catch {
      unkept = { value: parse(stored) }
    }
    window.dispatchEvent(new CustomEvent(event, { detail: stored }))
  }

  const follow = (listener: (value: T) => void) => {
    const heard = (change: Event) => {
      if (change instanceof StorageEvent && change.key !== null && change.key !== key)
        return
      listener(change instanceof CustomEvent ? parse(change.detail) : read())
    }
    window.addEventListener(event, heard)
    window.addEventListener("storage", heard)
    return () => {
      window.removeEventListener(event, heard)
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
