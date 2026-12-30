import * as React from "react"
import type { HeldFileReader, HeldFileSaver } from "../application/ports"
import {
  heldFileUrls,
  type HeldFileShown,
  type HeldFileUrls,
} from "../adapters/browser/held-file-urls"
import type { HeldFile, HeldFileFailure } from "../model"

type HeldFiles = { urls: HeldFileUrls; save: HeldFileSaver }

export type { HeldFileShown }

const HeldFilesContext = React.createContext<HeldFiles | null>(null)

const readerKeys = new WeakMap<HeldFileReader, number>()
let readersSeen = 0
const keyOfReader = (read: HeldFileReader) => {
  let key = readerKeys.get(read)
  if (key === undefined) readerKeys.set(read, (key = ++readersSeen))
  return key
}

export function HeldFilesProvider({
  read,
  save,
  children,
}: {
  read: HeldFileReader
  save: HeldFileSaver
  children: React.ReactNode
}) {
  return (
    <ReadingThrough key={keyOfReader(read)} read={read} save={save}>
      {children}
    </ReadingThrough>
  )
}

function ReadingThrough({
  read,
  save,
  children,
}: {
  read: HeldFileReader
  save: HeldFileSaver
  children: React.ReactNode
}) {
  const [urls] = React.useState(() => heldFileUrls(read))
  const value = React.useMemo(() => ({ urls, save }), [urls, save])
  return <HeldFilesContext.Provider value={value}>{children}</HeldFilesContext.Provider>
}

export function useHeldFile(
  conversationId: string | undefined,
  file: HeldFile,
): HeldFileShown | undefined {
  const urls = React.useContext(HeldFilesContext)?.urls
  const { digest, mediaType: mimeType, size } = file
  const subscribe = React.useCallback(
    (changed: () => void) =>
      urls && conversationId
        ? urls.watch(conversationId, { digest, mediaType: mimeType, size }, changed)
        : () => {},
    [urls, conversationId, digest, mimeType, size],
  )
  const snapshot = React.useCallback(
    () =>
      urls && conversationId
        ? urls.current(conversationId, { digest, mediaType: mimeType, size })
        : undefined,
    [urls, conversationId, digest, mimeType, size],
  )
  return React.useSyncExternalStore(subscribe, snapshot, snapshot)
}

export function useRetryHeldFile(
  conversationId: string | undefined,
  file: HeldFile,
): (() => void) | undefined {
  const urls = React.useContext(HeldFilesContext)?.urls
  const { digest, mediaType: mimeType, size } = file
  const retry = React.useCallback(() => {
    if (urls && conversationId)
      urls.retry(conversationId, { digest, mediaType: mimeType, size })
  }, [urls, conversationId, digest, mimeType, size])
  return urls && conversationId ? retry : undefined
}

export type HeldFileSaving = { state: "idle" } | { state: "saving" } | { state: "failed" }

export function useSaveHeldFile(
  conversationId: string | undefined,
  file: HeldFile,
  name: string,
): { saving: HeldFileSaving; save: (() => void) | undefined } {
  const held = React.useContext(HeldFilesContext)
  const [saving, setSaving] = React.useState<HeldFileSaving>({ state: "idle" })
  const going = React.useRef<AbortController | null>(null)
  React.useEffect(
    () => () => {
      going.current?.abort()
      going.current = null
    },
    [],
  )
  const { digest, mediaType: mimeType, size } = file
  const save = React.useCallback(() => {
    if (!held || !conversationId || going.current) return
    const reading = new AbortController()
    going.current = reading
    setSaving({ state: "saving" })
    held.urls
      .bytes(conversationId, { digest, mediaType: mimeType, size }, reading.signal)
      .then((bytes) => (reading.signal.aborted ? undefined : held.save(bytes, name)))
      .then(
        () => {
          if (reading.signal.aborted) return
          going.current = null
          setSaving({ state: "idle" })
        },
        () => {
          if (reading.signal.aborted) return
          going.current = null
          setSaving({ state: "failed" })
        },
      )
  }, [held, conversationId, digest, mimeType, size, name])
  return { saving, save: held && conversationId ? save : undefined }
}

export function useSaveBytes(): HeldFileSaver | undefined {
  return React.useContext(HeldFilesContext)?.save
}

export function heldFileFailureText(reason: HeldFileFailure): string {
  return {
    "not-held": "No longer kept",
    deleted: "Conversation deleted",
    damaged: "Did not arrive intact",
    unavailable: "Couldn’t load",
  }[reason]
}

export const HELD_FILE_NOT_SAVED_TEXT = "Couldn’t save"

export function useReadHeldFile(
  conversationId: string | undefined,
): ((file: HeldFile, signal: AbortSignal) => Promise<Blob>) | undefined {
  const urls = React.useContext(HeldFilesContext)?.urls
  const read = React.useCallback(
    async (file: HeldFile, signal: AbortSignal) => {
      if (!urls || !conversationId) throw new Error("No reader for held files")
      const { digest, mediaType: mimeType, size } = file
      const bytes = await urls.bytes(
        conversationId,
        { digest, mediaType: mimeType, size },
        signal,
      )
      return new Blob([bytes], { type: mimeType })
    },
    [urls, conversationId],
  )
  return urls && conversationId ? read : undefined
}
