import type { KeptDraftStore } from "../../application/ports"
import type { DraftImage } from "../../model/draft-images"
import type { KeptDraft } from "../../model/kept-draft"

const database = "nessa.desktop.composer-drafts"
const drafts = "drafts"
const files = "files"

type FileKey = [sessionId: string, imageId: string]
type KeptFile = { readonly key: FileKey; readonly bytes: Blob }

function open(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(database, 1)
    request.onupgradeneeded = () => {
      request.result.createObjectStore(drafts, { keyPath: "sessionId" })
      request.result.createObjectStore(files)
    }
    request.onsuccess = () => resolve(request.result)
    request.onerror = () => reject(request.error)
  })
}

async function run<T>(
  mode: IDBTransactionMode,
  act: (transaction: IDBTransaction) => () => T,
): Promise<T> {
  const db = await open()
  try {
    return await new Promise<T>((resolve, reject) => {
      const transaction = db.transaction([drafts, files], mode)
      const answer = act(transaction)
      transaction.oncomplete = () => resolve(answer())
      transaction.onerror = () => reject(transaction.error)
      transaction.onabort = () => reject(transaction.error)
    })
  } finally {
    db.close()
  }
}

const filesOf = (sessionId: string) => IDBKeyRange.bound([sessionId], [sessionId, []])

const imagesOf = (draft: KeptDraft): readonly DraftImage[] => [
  ...draft.images,
  ...draft.unsent.flatMap((message) => message.localImages ?? []),
]

function isKeptDraft(value: unknown): value is KeptDraft {
  if (!value || typeof value !== "object") return false
  const draft = value as Partial<KeptDraft>
  return (
    typeof draft.sessionId === "string" &&
    typeof draft.text === "string" &&
    Array.isArray(draft.images) &&
    Array.isArray(draft.quotes) &&
    Array.isArray(draft.unsent)
  )
}

const identity = (key: IDBValidKey) => JSON.stringify(key)

export function keptDraftStoreHere(): KeptDraftStore | undefined {
  return typeof indexedDB === "undefined" ? undefined : indexedDbKeptDrafts()
}

export function indexedDbKeptDrafts(): KeptDraftStore {
  const refused = new Set<string>()
  return {
    async read() {
      const found = await run("readonly", (transaction) => {
        const records = transaction.objectStore(drafts).getAll()
        const keys = transaction.objectStore(files).getAllKeys()
        const bytes = transaction.objectStore(files).getAll()
        return () => ({
          records: (records.result as unknown[]).filter(isKeptDraft),
          files: new Map(
            keys.result.map((key, at) => [identity(key), bytes.result[at] as Blob]),
          ),
        })
      })
      return found.records.map((draft) => {
        const here = (images: readonly DraftImage[]) =>
          images.map((image): DraftImage => {
            const bytes = found.files.get(identity([draft.sessionId, image.id]))
            return bytes
              ? { ...image, url: URL.createObjectURL(bytes) }
              : { ...image, url: "", lost: true }
          })
        return {
          ...draft,
          images: here(draft.images),
          unsent: draft.unsent.map((message) =>
            message.localImages
              ? { ...message, localImages: here(message.localImages) }
              : message,
          ),
        }
      })
    },
    async write(changes) {
      const held = await run("readonly", (transaction) => {
        const store = transaction.objectStore(files)
        const keys = [...changes.keys()].map((id) => store.getAllKeys(filesOf(id)))
        return () => keys.flatMap((request) => request.result)
      })
      const known = new Set(held.map(identity))
      const named = [...changes].flatMap(([id, draft]) =>
        draft
          ? imagesOf(draft).map((image) => ({
              key: [id, image.id] as FileKey,
              image,
            }))
          : [],
      )
      const wanted = new Set(named.map(({ key }) => identity(key)))
      const dropped = held.filter((key) => !wanted.has(identity(key)))
      if (dropped.length > 0) refused.clear()
      const read = await Promise.all(
        named
          .filter(
            ({ key, image }) =>
              !image.lost && !known.has(identity(key)) && !refused.has(identity(key)),
          )
          .map(async ({ key, image }) => ({ key, bytes: await bytesAt(image.url) })),
      )
      for (const { key, bytes } of read) if (!bytes) refused.add(identity(key))
      const added = read.flatMap(({ key, bytes }) => (bytes ? [{ key, bytes }] : []))
      const put = (kept: readonly KeptFile[]) =>
        run("readwrite", (transaction) => {
          const records = transaction.objectStore(drafts)
          const store = transaction.objectStore(files)
          for (const [id, draft] of changes)
            if (draft) records.put(draft)
            else records.delete(id)
          for (const key of dropped) store.delete(key)
          for (const file of kept) store.put(file.bytes, file.key)
          return () => undefined
        })
      try {
        await put(added)
      } catch (error) {
        if (added.length === 0) throw error
        await put([])
        for (const file of added)
          await run("readwrite", (transaction) => {
            transaction.objectStore(files).put(file.bytes, file.key)
            return () => undefined
          }).catch(() => refused.add(identity(file.key)))
      }
    },
  }
}

async function bytesAt(url: string): Promise<Blob | null> {
  try {
    return await (await fetch(url)).blob()
  } catch {
    return null
  }
}
