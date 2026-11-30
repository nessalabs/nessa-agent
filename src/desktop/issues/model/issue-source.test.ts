import { describe, expect, it } from "vitest"
import {
  currentSource,
  sourceAnswered,
  sourceAsked,
  sourceFrame,
  sourceRefused,
  type FeedSource,
  type SourceSeen,
} from "./issue-source"

const github = (
  version: number,
  repository: string,
  sync: SourceSeen["sync"] = { state: "idle" },
): SourceSeen => ({ kind: "github", repository, version, sync })

const on = (feed: number, source?: FeedSource) => ({
  feed,
  ...(source ? { source } : {}),
})

describe("a project's source, ordered by its feed", () => {
  it("keeps a frame that came after the read went out, whatever the versions say", () => {
    const asked = sourceAsked(on(1), { feed: 1 })
    const framed = sourceFrame(asked, {
      feed: 1,
      seen: github(1, "a/b", { state: "idle", lastOutcome: "complete" }),
    })
    const late = sourceAnswered(framed, {
      feed: 1,
      seen: github(1, "a/b", { state: "syncing" }),
    })
    expect(currentSource(late)).toMatchObject({ sync: { lastOutcome: "complete" } })
  })

  it("takes a read's answer over a frame that came before the read went out", () => {
    const framed = sourceFrame(on(1), { feed: 1, seen: github(1, "a/old") })
    const asked = sourceAsked(framed, { feed: 1 })
    expect(currentSource(asked)).toMatchObject({ repository: "a/old" })
    const answered = sourceAnswered(asked, { feed: 1, seen: github(1, "a/new") })
    expect(currentSource(answered)).toMatchObject({ repository: "a/new" })
  })

  it("takes every frame on the feed as the latest word: a rename, a failed sync", () => {
    const one = sourceFrame(on(1), { feed: 1, seen: github(2, "a/old") })
    const renamed = sourceFrame(one, { feed: 1, seen: github(2, "a/new") })
    const failed = sourceFrame(renamed, {
      feed: 1,
      seen: github(2, "a/new", { state: "idle", lastOutcome: "unauthorized" }),
    })
    expect(currentSource(failed)).toMatchObject({
      repository: "a/new",
      sync: { lastOutcome: "unauthorized" },
    })
  })

  it("drops another feed's word, and knows nothing once a new feed opens", () => {
    const held = sourceFrame(on(1), { feed: 1, seen: github(1, "a/b") })
    const reopened = { ...held, feed: 2 }
    expect(currentSource(reopened)).toBeUndefined()
    const stale = sourceFrame(reopened, { feed: 1, seen: github(5, "a/late") })
    expect(currentSource(stale)).toBeUndefined()
    const answered = sourceAnswered(sourceAsked(reopened, { feed: 2 }), {
      feed: 2,
      seen: github(1, "a/b"),
    })
    expect(currentSource(answered)).toMatchObject({ repository: "a/b" })
  })

  it("says a refused read only when nothing newer was heard on the feed", () => {
    const asked = sourceAsked(on(1), { feed: 1 })
    expect(currentSource(sourceRefused(asked, { feed: 1, code: "x" }))).toBe("unreadable")
    const framed = sourceFrame(asked, { feed: 1, seen: github(3, "a/b") })
    const late = sourceRefused(framed, { feed: 1, code: "x" })
    expect(late).toBe(framed)
    expect(currentSource(late)).toMatchObject({ version: 3 })
  })
})
