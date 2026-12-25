import type { CopiesSource } from "../../application/ports"
import { whenUsed } from "./when-used"

export function copiesWhenUsed(load: () => Promise<CopiesSource>): CopiesSource {
  const { part, follow } = whenUsed(load)
  return {
    standing: async () => (await part()).standing(),
    statesOf: async (artifacts) => (await part()).statesOf(artifacts),
    rows: async (computerId, after) => (await part()).rows(computerId, after),
    open: async (copy) => (await part()).open(copy),
    change: async (requestId, change) => (await part()).change(requestId, change),
    follow,
  }
}
