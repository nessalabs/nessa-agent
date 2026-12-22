import { CloudRefused } from "../../../cloud/model/refusal"
import type { PublishSource } from "../../application/ports"

export function publishWhenUsed(load: () => Promise<PublishSource>): PublishSource {
  let loaded: PublishSource | undefined
  let loading: Promise<PublishSource> | undefined
  const waiting = new Set<(source: PublishSource) => void>()
  const source = () => {
    loading ??= load().then(
      (made) => {
        loaded = made
        for (const start of waiting) start(made)
        waiting.clear()
        return made
      },
      () => {
        loading = undefined
        throw new CloudRefused({ kind: "offline" })
      },
    )
    return loading
  }
  return {
    standing: async (artifact) => (await source()).standing(artifact),
    publishedAmong: async (artifacts) => (await source()).publishedAmong(artifacts),
    pages: async (after) => (await source()).pages(after),
    page: async (pageId) => (await source()).page(pageId),
    releases: async (pageId, after) => (await source()).releases(pageId, after),
    people: async (pageId, after) => (await source()).people(pageId, after),
    clash: async (pageId) => (await source()).clash(pageId),
    visits: async (pageId, span) => (await source()).visits(pageId, span),
    contentCopies: async (pageId, after) => (await source()).contentCopies(pageId, after),
    bring: async (requestId, from) => (await source()).bring(requestId, from),
    change: async (requestId, change) => (await source()).change(requestId, change),
    follow: (changed) => {
      if (loaded) return loaded.follow(changed)
      let stop: (() => void) | undefined
      const start = (made: PublishSource) => {
        stop = made.follow(changed)
      }
      waiting.add(start)
      return () => {
        waiting.delete(start)
        stop?.()
      }
    },
  }
}
