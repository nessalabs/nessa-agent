import type { ArtifactDraftStore } from "../../application/ports"
import type { StoredDraft } from "../../model/artifact-draft"
import { artifactIdentity, sameArtifact, type ArtifactKey } from "../../model/artifacts"

const database = "nessa.desktop.artifact-drafts"
const objects = "drafts"

function open(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(database, 1)
    request.onupgradeneeded = () => request.result.createObjectStore(objects)
    request.onsuccess = () => resolve(request.result)
    request.onerror = () => reject(request.error)
  })
}

async function run<T>(
  mode: IDBTransactionMode,
  act: (store: IDBObjectStore) => IDBRequest<T>,
): Promise<T> {
  const db = await open()
  try {
    return await new Promise<T>((resolve, reject) => {
      const transaction = db.transaction(objects, mode)
      const request = act(transaction.objectStore(objects))
      transaction.oncomplete = () => resolve(request.result)
      transaction.onerror = () => reject(transaction.error)
      transaction.onabort = () => reject(transaction.error)
    })
  } finally {
    db.close()
  }
}

export function isStoredDraft(value: unknown, key: ArtifactKey): value is StoredDraft {
  if (!value || typeof value !== "object") return false
  const draft = value as Partial<StoredDraft>
  return (
    draft.key !== undefined &&
    sameArtifact(draft.key, key) &&
    typeof draft.baseVersion === "number" &&
    typeof draft.baseText === "string" &&
    typeof draft.text === "string" &&
    Array.isArray(draft.kept) &&
    (draft.phase === "editing" ||
      draft.phase === "conflict" ||
      draft.phase === "failed" ||
      draft.phase === "cap")
  )
}

export function draftStoreHere(): ArtifactDraftStore {
  return typeof indexedDB === "undefined" ? memoryDraftStore() : indexedDbDraftStore()
}

export function indexedDbDraftStore(): ArtifactDraftStore {
  return {
    async read(key) {
      const found = await run<unknown>("readonly", (store) =>
        store.get(artifactIdentity(key)),
      )
      return isStoredDraft(found, key) ? found : undefined
    },
    async write(draft) {
      await run("readwrite", (store) => store.put(draft, artifactIdentity(draft.key)))
    },
    async remove(key) {
      await run("readwrite", (store) => store.delete(artifactIdentity(key)))
    },
  }
}

export function memoryDraftStore(): ArtifactDraftStore {
  const held = new Map<string, StoredDraft>()
  return {
    async read(key) {
      return held.get(artifactIdentity(key))
    },
    async write(draft) {
      held.set(artifactIdentity(draft.key), draft)
    },
    async remove(key) {
      held.delete(artifactIdentity(key))
    },
  }
}
