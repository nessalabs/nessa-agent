import type {
  KeptAt,
  KeptChange,
  KeptDocsStore,
  KeptRecord,
} from "../../application/kept"

const DATABASE = "nessa.kept-docs"
const DOCS = "docs"
const FORGETTING = "forgetting"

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

export function mayWrite(
  before: KeptRecord | undefined,
  creates: boolean,
  isForgotten: boolean,
): boolean {
  return !isForgotten && (creates || before !== undefined)
}

export function indexedDbKeptDocs(): KeptDocsStore {
  let opening: Promise<IDBDatabase> | undefined
  const open = () => {
    opening ??= new Promise<IDBDatabase>((resolve, reject) => {
      const asked = indexedDB.open(DATABASE, 1)
      asked.onupgradeneeded = () => {
        asked.result.createObjectStore(DOCS, { keyPath: ["scope", "stream", "key"] })
        asked.result.createObjectStore(FORGETTING, { keyPath: "scope" })
      }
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
    run: (
      docs: IDBObjectStore,
      answer: (value: T) => void,
      forgetting: IDBObjectStore,
    ) => void,
  ): Promise<T> => {
    const database = await open()
    return new Promise<T>((resolve, reject) => {
      const transaction = database.transaction([DOCS, FORGETTING], mode, {
        durability: "strict",
      })
      let answered: { value: T } | undefined
      const fail = () => reject(transaction.error ?? new Error("The disk refused"))
      transaction.onabort = fail
      transaction.onerror = fail
      transaction.oncomplete = () => {
        if (answered === undefined) fail()
        else resolve(answered.value)
      }
      run(
        transaction.objectStore(DOCS),
        (value) => (answered = { value }),
        transaction.objectStore(FORGETTING),
      )
    })
  }

  const idOf = ({ scope, stream, key }: KeptAt) => [scope, stream, key]

  const write = (at: KeptAt, change: KeptChange, creates: boolean) =>
    within<KeptRecord | undefined>("readwrite", (table, answer, forgetting) => {
      const forgotten: IDBRequest<number> = forgetting.count(at.scope)
      const asked: IDBRequest<KeptRecord | undefined> = table.get(idOf(at))
      asked.onsuccess = () => {
        const next = mayWrite(asked.result, creates, forgotten.result > 0)
          ? changedRecord(at, asked.result, change)
          : undefined
        if (next !== undefined) table.put(next)
        answer(next)
      }
    })

  return {
    all: () =>
      within<KeptRecord[]>("readonly", (table, answer) => {
        const asked: IDBRequest<KeptRecord[]> = table.getAll()
        asked.onsuccess = () => answer(asked.result)
      }),
    add: (at, change) => write(at, change, true),
    change: (at, change) => write(at, change, false),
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
    forget: (scope) =>
      within<void>("readwrite", (table, answer, forgetting) => {
        forgetting.put({ scope })
        table.delete(IDBKeyRange.bound([scope], [scope, []]))
        answer()
      }),
    forgetting: () =>
      within<string[]>("readonly", (_, answer, forgetting) => {
        const asked: IDBRequest<{ scope: string }[]> = forgetting.getAll()
        asked.onsuccess = () => answer(asked.result.map(({ scope }) => scope))
      }),
    forgot: (scope) =>
      within<void>("readwrite", (_, answer, forgetting) => {
        forgetting.delete(scope)
        answer()
      }),
  }
}
