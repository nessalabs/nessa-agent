import { describe, expect, it } from "vitest"
import { currentSource, sourceArrived, sourceSeen, type SourceSeen } from "./issue-source"

const github = (
  version: number,
  repository: string,
  sync: SourceSeen["sync"] = { state: "idle" },
): SourceSeen => ({ kind: "github", repository, version, sync })

const on = (feed: number, phase = "loading") => ({ feed, phase })

describe("a project's source, as its follow tells it", () => {
  it("takes the latest word, whatever the versions say: a rename, a failed sync", () => {
    const one = sourceArrived(on(1), { feed: 1, seen: github(2, "a/old") })
    const renamed = sourceArrived(one, { feed: 1, seen: github(2, "a/new") })
    const failed = sourceArrived(renamed, {
      feed: 1,
      seen: github(2, "a/new", { state: "idle", lastOutcome: "not_signed_in" }),
    })
    expect(currentSource(failed)).toMatchObject({
      repository: "a/new",
      sync: { lastOutcome: "not_signed_in" },
    })
  })

  it("drops another feed's word, and knows nothing once a new feed opens", () => {
    const held = sourceArrived(on(1), { feed: 1, seen: github(1, "a/b") })
    const reopened = { ...held, feed: 2 }
    expect(currentSource(reopened)).toBeUndefined()
    const stale = sourceArrived(reopened, { feed: 1, seen: github(5, "a/late") })
    expect(currentSource(stale)).toBeUndefined()
    const told = sourceArrived(reopened, { feed: 2, seen: github(1, "a/b") })
    expect(currentSource(told)).toMatchObject({ repository: "a/b" })
  })

  it("stops counting once it can't be read, and is known again after", () => {
    const held = sourceArrived(on(1, "live"), { feed: 1, seen: github(1, "a/b") })
    const lost = sourceArrived(held, { feed: 1, seen: "unreadable" })
    expect(currentSource(lost)).toBe("unreadable")
    const again = sourceArrived(lost, { feed: 1, seen: github(1, "a/b") })
    expect(currentSource(again)).toEqual(github(1, "a/b"))
  })

  it("stays the same object until a word of it changes, a board read again too", () => {
    const told = (boardRevision: number) =>
      sourceSeen({
        source: { kind: "provider" },
        sync: { state: "idle", sourceVersion: 3 },
        boardRevision,
      })
    const held = sourceArrived(on(1), { feed: 1, seen: told(1) })
    expect(sourceArrived(held, { feed: 1, seen: told(1) })).toBe(held)
    const reread = sourceArrived(held, { feed: 1, seen: told(2) })
    expect(currentSource(reread)).not.toBe(currentSource(held))
  })

  it("is unreadable once the copy is live and none was told", () => {
    expect(currentSource(on(1))).toBeUndefined()
    expect(currentSource(on(1, "live"))).toBe("unreadable")
  })
})
