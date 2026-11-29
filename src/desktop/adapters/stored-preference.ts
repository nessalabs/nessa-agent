import { useEffect, useState } from "react"

/**
 * A preference remembered in this webview's storage and shared by every
 * reader in the window: choosing it in Settings changes the window at once,
 * and a window beside it follows through the storage event. Theme, icon
 * family, workspace layout, tint, motion, and each on-or-off preference
 * (`window-preferences.ts`: greeting, drifting light, ⌘-click beside, running
 * first, the picture in conversations, the subagents preview) are each one of these. What agents drive is the store's, not one of these —
 * the overview's filter is kept between launches by the workspace's own
 * `RememberedFilter`.
 *
 * Storage can be missing or refuse access (a private window, cleared site
 * data). Reading then falls back to what `parse` makes of nothing; choosing
 * still applies to this window, and simply is not remembered.
 *
 * `parse` owns what a stored or announced value means, and is given whatever
 * arrived — a string, `null`, or anything else — so a value this build does
 * not know falls back rather than leaking through.
 */
export interface StoredPreference<T> {
  /** The value and a way to choose another; every reader in the window follows. */
  usePreference(): readonly [T, (next: T) => void]
  /**
   * The value in force in this window, for a change worked out from it
   * outside React: the last choice storage refused to keep, else what it holds.
   */
  current(): T
  /** Chooses another value, as the hook's chooser does. */
  choose(next: T): void
  /**
   * Calls `listener` with each value chosen from now on, in this window or
   * the windows beside it, for a reader outside React. Returns the way to stop.
   */
  follow(listener: (value: T) => void): () => void
}

export function storedPreference<T>({
  key,
  event,
  parse,
  serialize = String,
  storage = () => window.localStorage,
}: {
  /** The storage key. */
  key: string
  /** The window event that tells this window's readers of a change. */
  event: string
  parse: (stored: unknown) => T
  serialize?: (value: T) => string
  /** Where it is remembered: the webview's local storage, unless a test passes its own. */
  storage?: () => Pick<Storage, "getItem" | "setItem">
}): StoredPreference<T> {
  const read = (): T => {
    try {
      return parse(storage().getItem(key))
    } catch {
      return parse(null)
    }
  }
  // A choice storage refused to keep, still in force in this window, so the
  // next change is worked out from it rather than from what storage holds.
  // A successful write, or another window's change, ends it.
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
      // Not remembered; the choice still applies to this window.
      unkept = { value: parse(stored) }
    }
    window.dispatchEvent(new CustomEvent(event, { detail: stored }))
  }

  const follow = (listener: (value: T) => void) => {
    const heard = (change: Event) => {
      if (change instanceof StorageEvent && change.key !== null && change.key !== key)
        return
      // This window's own change carries its value, so it applies even
      // where storage refused to keep it.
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
