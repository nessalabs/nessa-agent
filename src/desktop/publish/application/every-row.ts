import { CloudRefused } from "../../cloud/model/refusal"

export interface RowsAnswer<T> {
  readonly rows: readonly T[]
  readonly next?: string | undefined
}

export async function everyRow<T>(
  read: (after?: string) => Promise<RowsAnswer<T>>,
): Promise<readonly T[]> {
  const rows: T[] = []
  const asked = new Set<string>()
  let after: string | undefined
  do {
    const answer = await read(after)
    rows.push(...answer.rows)
    after = answer.next
    if (after !== undefined && asked.has(after))
      throw new CloudRefused({ kind: "malformed" })
    if (after !== undefined) asked.add(after)
  } while (after !== undefined)
  return rows
}
