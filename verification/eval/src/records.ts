import { readFileSync } from "node:fs"
import type {
  Effect,
  CanaryEndpoints,
  EffectLog,
  RecordKey,
  RecordReader,
  RecordRow,
  RecordSnapshot,
  RecordSource,
} from "./api.ts"
import { NotReachedError } from "./api.ts"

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

export function mergeRecordSources(sources: readonly RecordSource[]): RecordSource {
  const owners = new Map<string, RecordSource>()
  for (const source of sources)
    for (const record of source.records) {
      if (owners.has(record))
        throw new Error(`two record sources read the record ${record}`)
      owners.set(record, source)
    }
  return {
    records: [...owners.keys()],
    rows: async (record, scope) => {
      const owner = owners.get(record)
      if (owner === undefined) throw new Error(`no reader for the record ${record}`)
      return owner.rows(record, scope)
    },
  }
}

export const NO_EFFECTS: EffectLog = {
  all: async () => {
    throw new NotReachedError(["effects.canary"])
  },
  since: async () => {
    throw new NotReachedError(["effects.canary"])
  },
  canary: () => {
    throw new NotReachedError(["effects.canary"])
  },
}

export function effectsFile(
  path: string,
  canary: { readonly endpoints: CanaryEndpoints; scan(): void },
): EffectLog {
  const all = async (): Promise<readonly Effect[]> => {
    canary.scan()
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
    canary: () => canary.endpoints,
  }
}
