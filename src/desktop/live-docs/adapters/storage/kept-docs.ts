import type {
  KeptAt,
  KeptChange,
  KeptDocsStore,
  KeptRecord,
} from "../../application/kept"

const DATABASE = "nessa.kept-docs"
const TABLE = "docs"

export function changedRecord(
  { scope, stream, key }: KeptAt,
  before: KeptRecord | undefined,
  change: KeptChange,
): KeptRecord {
  const name = change.name ?? before?.name
  return {
    scope,
    stream,
    key,
    ...(name === undefined ? {} : { name }),
    canWrite: change.canWrite ?? before?.canWrite ?? false,
    numbers: [...new Set([...(before?.numbers ?? []), ...(change.numbers ?? [])])],
  }
}

export function withoutNumber(record: KeptRecord): [KeptRecord, number | undefined] {
  const [number, ...numbers] = record.numbers
  return [{ ...record, numbers }, number]
}

export function indexedDbKeptDocs(): KeptDocsStore {
  let opening: Promise<IDBDatabase> | undefined
  const open = () => {
    opening ??= new Promise<IDBDatabase>((resolve, reject) => {
      const asked = indexedDB.open(DATABASE, 1)
      asked.onupgradeneeded = () =>
        asked.result.createObjectStore(TABLE, { keyPath: ["scope", "stream", "key"] })
      asked.onsuccess = () => {
        asked.result.onclose = () => (opening = undefined)
        asked.result.onversionchange = () => {
          asked.result.close()
          opening = undefined
        }
        resolve(asked.result)
      }
      asked.onerror = () => reject(asked.error ?? new Error("The disk refused"))
    }).catch((cause: unknown) => {
      opening = undefined
      throw cause
    })
    return opening
  }

  const within = async <T>(
    mode: IDBTransactionMode,
    run: (table: IDBObjectStore, answer: (value: T) => void) => void,
  ): Promise<T> => {
    const database = await open()
    return new Promise<T>((resolve, reject) => {
      const transaction = database.transaction(TABLE, mode, { durability: "strict" })
      let answered: { value: T } | undefined
      const fail = () => reject(transaction.error ?? new Error("The disk refused"))
      transaction.onabort = fail
      transaction.onerror = fail
      transaction.oncomplete = () => {
        if (answered === undefined) fail()
        else resolve(answered.value)
      }
      run(transaction.objectStore(TABLE), (value) => (answered = { value }))
    })
  }

  const idOf = ({ scope, stream, key }: KeptAt) => [scope, stream, key]

  return {
    all: () =>
      within<KeptRecord[]>("readonly", (table, answer) => {
        const asked: IDBRequest<KeptRecord[]> = table.getAll()
        asked.onsuccess = () => answer(asked.result)
      }),
    add: (at, change) =>
      within<KeptRecord>("readwrite", (table, answer) => {
        const asked: IDBRequest<KeptRecord | undefined> = table.get(idOf(at))
        asked.onsuccess = () => {
          const next = changedRecord(at, asked.result, change)
          table.put(next)
          answer(next)
        }
      }),
    takeNumber: (at) =>
      within<{ canWrite: boolean; number?: number }>("readwrite", (table, answer) => {
        const asked: IDBRequest<KeptRecord | undefined> = table.get(idOf(at))
        asked.onsuccess = () => {
          if (asked.result === undefined) return answer({ canWrite: false })
          const [rest, number] = withoutNumber(asked.result)
          if (number === undefined) return answer({ canWrite: rest.canWrite })
          table.put(rest)
          answer({ canWrite: rest.canWrite, number })
        }
      }),
    drop: (at) =>
      within<void>("readwrite", (table, answer) => {
        table.delete(idOf(at))
        answer()
      }),
  }
}
