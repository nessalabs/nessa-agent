import { artifactRefKey, type ArtifactRef } from "../../cloud/model/artifact-ref"
import type { Answered } from "../model/library-where"

export const placesAtOnce = 100

export interface PlaceReads<V> {
  readonly read: () => Promise<Answered<V>>
  readonly forget: () => void
}

export function placeReads<V>(
  ask: (artifacts: readonly ArtifactRef[]) => Promise<ReadonlyMap<string, V>>,
  wanted: () => readonly ArtifactRef[],
): PlaceReads<V> {
  let known = new Map<string, V | null>()
  return {
    forget: () => {
      known = new Map()
    },
    read: async () => {
      const into = known
      const missing = wanted().filter((each) => !into.has(artifactRefKey(each)))
      const batches: (readonly ArtifactRef[])[] = []
      for (let from = 0; from < missing.length; from += placesAtOnce)
        batches.push(missing.slice(from, from + placesAtOnce))
      const answers = await Promise.all(batches.map(ask))
      batches.forEach((batch, at) => {
        for (const each of batch) {
          const key = artifactRefKey(each)
          into.set(key, answers[at]?.get(key) ?? null)
        }
      })
      return new Map(into)
    },
  }
}
