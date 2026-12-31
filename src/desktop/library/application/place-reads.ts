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
  const nothing = () => ({
    known: new Map<string, V | null>(),
    asking: new Map<string, Promise<void>>(),
  })
  let epoch = nothing()
  return {
    forget: () => {
      epoch = nothing()
    },
    read: async () => {
      const { known, asking } = epoch
      const askFor = async (batch: readonly ArtifactRef[]) => {
        try {
          const answer = await new Promise<ReadonlyMap<string, V>>((resolve) =>
            resolve(ask(batch)),
          )
          for (const each of batch) {
            const key = artifactRefKey(each)
            known.set(key, answer.get(key) ?? null)
          }
        } finally {
          for (const each of batch) asking.delete(artifactRefKey(each))
        }
      }
      const unread = wanted().filter((each) => !known.has(artifactRefKey(each)))
      const seen = new Set<string>()
      const missing: ArtifactRef[] = []
      for (const each of unread) {
        const key = artifactRefKey(each)
        if (asking.has(key) || seen.has(key)) continue
        seen.add(key)
        missing.push(each)
      }
      for (let from = 0; from < missing.length; from += placesAtOnce) {
        const batch = missing.slice(from, from + placesAtOnce)
        const asked = askFor(batch)
        for (const each of batch) asking.set(artifactRefKey(each), asked)
      }
      await Promise.all(new Set(unread.map((each) => asking.get(artifactRefKey(each)))))
      return new Map(known)
    },
  }
}
