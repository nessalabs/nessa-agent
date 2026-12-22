import type { CopiesSource } from "../../cloud/application/ports"
import { artifactRefKey, type ArtifactRef } from "../../cloud/model/artifact-ref"
import type { CopyState, CopyStates } from "../../cloud/model/copies"
import type { PublishSource } from "../../publish/application/ports"
import type { PublishedPage } from "../../publish/model/page"
import { livePages, type LivePages } from "../model/library-where"

export const statesAtOnce = 100

export interface CopyReads {
  readonly read: () => Promise<CopyStates>
  readonly forget: () => void
}

export function copyReads(
  source: Pick<CopiesSource, "statesOf">,
  wanted: () => readonly ArtifactRef[],
): CopyReads {
  let known = new Map<string, CopyState>()
  return {
    forget: () => {
      known = new Map()
    },
    read: async () => {
      const into = known
      const missing = wanted().filter((each) => !into.has(artifactRefKey(each)))
      const asks: Promise<CopyStates>[] = []
      for (let from = 0; from < missing.length; from += statesAtOnce)
        asks.push(source.statesOf(missing.slice(from, from + statesAtOnce)))
      for (const states of await Promise.all(asks))
        for (const [key, state] of states) into.set(key, state)
      return new Map(into)
    },
  }
}

export async function readLivePages(
  source: Pick<PublishSource, "pages">,
): Promise<LivePages> {
  const pages: PublishedPage[] = []
  let after: string | undefined
  do {
    const answer = await source.pages(after)
    pages.push(...answer.pages)
    after = answer.next
  } while (after !== undefined)
  return livePages(pages)
}
