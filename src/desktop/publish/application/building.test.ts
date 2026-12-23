import { describe, expect, it } from "vitest"
import type { PageClash } from "../model/clash"
import type { PublishedPage } from "../model/page"
import type { PublishSource } from "./ports"
import { readSharing } from "./sharing"

const clash: PageClash = {
  change: 1,
  theirs: { personId: "maya", by: "Maya", at: 1 },
  yours: { personId: "you", at: 2 },
  merge: { kind: "not_started" },
}

describe("reading a page to build on", () => {
  it("[BUILDUI-001|test|page-read-first] a publish between the reads leaves the older change number with the newer clash", async () => {
    let live = 1
    const after = <T>(value: T) => {
      live += 1
      return Promise.resolve(value)
    }
    const source: Partial<PublishSource> = {
      page: () => after({ pageId: "page", kind: "app", change: live } as PublishedPage),
      people: async () => ({ people: [] }),
      building: (page) => after({ page, clash: live > 1 ? clash : null }),
    }
    const { standing, clash: found } = await readSharing(source as PublishSource, {
      pageId: "page",
    })
    expect(standing).toMatchObject({ page: { change: 1 } })
    expect(found).toEqual(clash)
  })

  it("[BUILDUI-002|test|one-answer] the version offered comes with the clash, not with the page read before it", async () => {
    const page = { pageId: "page", kind: "app", ready: { version: 7, at: 1 } }
    const source: Partial<PublishSource> = {
      page: async () => page as PublishedPage,
      people: async () => ({ people: [] }),
      building: async (seen) => ({
        page: { ...seen, ready: { version: 8, at: 2 } },
        clash: null,
      }),
    }
    const read = await readSharing(source as PublishSource, { pageId: "page" })
    expect(read).toMatchObject({
      standing: { page: { ready: { version: 8 } } },
      clash: null,
    })
  })
})
