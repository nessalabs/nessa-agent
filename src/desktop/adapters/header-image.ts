import { createContext, useCallback, useContext, useSyncExternalStore } from "react"
import {
  checkHeaderImage,
  defaultHeaderFraming,
  parseHeaderFraming,
  type HeaderFraming,
  type HeaderImageRefusal,
} from "../model/header-image"
import { storedPreference } from "./stored-preference"

const database = "nessa.desktop"
const store = "header"
const key = "image"

function open(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(database, 1)
    request.onupgradeneeded = () => request.result.createObjectStore(store)
    request.onsuccess = () => resolve(request.result)
    request.onerror = () => reject(request.error)
  })
}

async function run<T>(
  mode: IDBTransactionMode,
  act: (objects: IDBObjectStore) => IDBRequest<T>,
): Promise<T> {
  const db = await open()
  try {
    return await new Promise<T>((resolve, reject) => {
      const request = act(db.transaction(store, mode).objectStore(store))
      request.onsuccess = () => resolve(request.result)
      request.onerror = () => reject(request.error)
    })
  } finally {
    db.close()
  }
}

interface Held {
  readonly blob: Blob
  readonly url: string
  still: string | null
}

export interface HeaderImageStore {
  subscribe(listener: () => void): () => void
  blob(): Blob | null
  pictureUrl(still: boolean): string | null
  choose(next: Blob): void
  clear(): void
}

export function createHeaderImageStore(): HeaderImageStore {
  let held: Held | null = null
  let asked = false
  let touched = false
  const listeners = new Set<() => void>()
  const drawing = new WeakSet<Held>()
  const notify = () => listeners.forEach((listener) => listener())

  function hold(blob: Blob | null) {
    if (held) {
      URL.revokeObjectURL(held.url)
      if (held.still && held.still !== held.url) URL.revokeObjectURL(held.still)
    }
    held = blob ? { blob, url: URL.createObjectURL(blob), still: null } : null
    notify()
  }

  function subscribe(listener: () => void) {
    listeners.add(listener)
    if (!asked) {
      asked = true
      run<unknown>("readonly", (objects) => objects.get(key))
        .then((stored) => {
          if (stored instanceof Blob && !touched) hold(stored)
        })
        .catch(() => {})
    }
    return () => {
      listeners.delete(listener)
    }
  }

  function drawStill(picture: Held) {
    if (picture.blob.type !== "image/gif") {
      picture.still = picture.url
      notify()
      return
    }
    if (typeof createImageBitmap !== "function") return
    createImageBitmap(picture.blob)
      .then((frame) => {
        const canvas = document.createElement("canvas")
        canvas.width = frame.width
        canvas.height = frame.height
        canvas.getContext("2d")?.drawImage(frame, 0, 0)
        frame.close()
        canvas.toBlob((still) => {
          if (!still || held !== picture) return
          picture.still = URL.createObjectURL(still)
          notify()
        })
      })
      .catch(() => {})
  }

  return {
    subscribe,
    blob: () => held?.blob ?? null,
    pictureUrl(still: boolean): string | null {
      if (!held) return null
      if (!still) return held.url
      if (held.still === null) {
        const picture = held
        queueMicrotask(() => {
          if (held === picture && picture.still === null && !drawing.has(picture)) {
            drawing.add(picture)
            drawStill(picture)
          }
        })
      }
      return held.still
    },
    choose(next: Blob) {
      touched = true
      hold(next)
      run("readwrite", (objects) => objects.put(next, key)).catch(() => {})
    },
    clear() {
      touched = true
      hold(null)
      run("readwrite", (objects) => objects.delete(key)).catch(() => {})
    },
  }
}

export const HeaderImageContext = createContext<HeaderImageStore>(
  createHeaderImageStore(),
)

export function useHeaderImage() {
  const imageStore = useContext(HeaderImageContext)
  const image = useSyncExternalStore(imageStore.subscribe, imageStore.blob)

  const choose = useCallback(
    (next: Blob) => {
      imageStore.choose(next)
    },
    [imageStore],
  )

  const clear = useCallback(() => {
    imageStore.clear()
  }, [imageStore])

  return [image, choose, clear] as const
}

export function useHeaderPictureUrl(still = false): string | null {
  const imageStore = useContext(HeaderImageContext)
  return useSyncExternalStore(imageStore.subscribe, () => imageStore.pictureUrl(still))
}

const framingPreference = storedPreference({
  key: "nessa.desktop.header-framing",
  event: "nessa:header-framing",
  parse: (stored): HeaderFraming => {
    try {
      return parseHeaderFraming(typeof stored === "string" ? JSON.parse(stored) : null)
    } catch {
      return defaultHeaderFraming
    }
  },
  serialize: (framing: HeaderFraming) => JSON.stringify(framing),
})

export const useHeaderFraming = framingPreference.usePreference

const tintPreference = storedPreference({
  key: "nessa.desktop.tint-from-picture",
  event: "nessa:tint-from-picture",
  parse: (stored) => stored !== "off",
  serialize: (tint: boolean) => (tint ? "on" : "off"),
})

export const useTintFromPicture = tintPreference.usePreference

export function useChooseHeaderPicture({
  onChosen,
  onRefused,
}: {
  onChosen?: () => void
  onRefused?: (reason: HeaderImageRefusal) => void
} = {}): () => void {
  const [, choose] = useHeaderImage()
  const [, keepFraming] = useHeaderFraming()
  return useCallback(() => {
    const input = document.createElement("input")
    input.type = "file"
    input.accept = "image/*"
    input.addEventListener(
      "change",
      () => {
        const file = input.files?.[0]
        if (!file) return
        const check = checkHeaderImage(file)
        if (!check.ok) {
          onRefused?.(check.reason)
          return
        }
        choose(file)
        keepFraming(defaultHeaderFraming)
        onChosen?.()
      },
      { once: true },
    )
    input.click()
  }, [choose, keepFraming, onChosen, onRefused])
}
