import { readFileSync } from "node:fs"
import type {
  Effect,
  EffectLog,
  RecordKey,
  RecordReader,
  RecordRow,
  RecordSnapshot,
  RecordSource,
} from "./api.ts"

export function compareKeys(left: RecordKey, right: RecordKey): number {
  const length = Math.min(left.length, right.length)
  for (let index = 0; index < length; index += 1) {
    const a = left[index]
    const b = right[index]
    if (a === b) continue
    if (typeof a === "number" && typeof b === "number") return a - b
    if (typeof a === "number") return -1
    if (typeof b === "number") return 1
    return a < b ? -1 : 1
  }
  return left.length - right.length
}

export function orderedByKey<T extends { readonly key: RecordKey }>(
  rows: readonly T[],
): readonly T[] {
  return [...rows].sort((left, right) => compareKeys(left.key, right.key))
}

export function createRecordReader(source: RecordSource): RecordReader {
  const read = async <T>(record: string, scope?: string) => {
    if (!source.records.includes(record))
      throw new Error(`no reader for the record ${record}`)
    return orderedByKey(await source.rows(record, scope)) as readonly RecordRow<T>[]
  }
  return {
    records: source.records,
    read,
    async last<T>(record: string, scope?: string) {
      const rows = await read<T>(record, scope)
      return rows.at(-1)
    },
    async snapshot(records, scope) {
      const entries = await Promise.all(
        records.map(async (record) => [record, await read(record, scope)] as const),
      )
      return Object.fromEntries(entries) as RecordSnapshot
    },
  }
}

export const noRecords: RecordSource = {
  records: [],
  rows: async () => [],
}

export function effectsFile(path: string): EffectLog {
  const all = async (): Promise<readonly Effect[]> => {
    let text: string
    try {
      text = readFileSync(path, "utf8")
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code === "ENOENT") return []
      throw error
    }
    const effects = text
      .split("\n")
      .filter((line) => line.trim().length > 0)
      .map((line) => JSON.parse(line) as Effect)
    return [...effects].sort((left, right) => left.seq - right.seq)
  }
  return {
    all,
    since: async (seq) => (await all()).filter((effect) => effect.seq > seq),
  }
}
