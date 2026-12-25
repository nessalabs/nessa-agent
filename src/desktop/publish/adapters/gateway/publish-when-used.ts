import { whenUsed } from "../../../cloud/adapters/gateway/when-used"
import type { PublishSource } from "../../application/ports"

export function publishWhenUsed(load: () => Promise<PublishSource>): PublishSource {
  const { part, follow } = whenUsed(load)
  return {
    standing: async (artifact) => (await part()).standing(artifact),
    publishedAmong: async (artifacts) => (await part()).publishedAmong(artifacts),
    pages: async (gatewayId, after) => (await part()).pages(gatewayId, after),
    page: async (pageId) => (await part()).page(pageId),
    releases: async (pageId, after) => (await part()).releases(pageId, after),
    people: async (pageId, after) => (await part()).people(pageId, after),
    building: async (page) => (await part()).building(page),
    visits: async (pageId, span) => (await part()).visits(pageId, span),
    contentCopies: async (pageId, after) => (await part()).contentCopies(pageId, after),
    bring: async (requestId, from) => (await part()).bring(requestId, from),
    change: async (requestId, change) => (await part()).change(requestId, change),
    follow,
  }
}
