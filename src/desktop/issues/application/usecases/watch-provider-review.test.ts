import { describe, expect, it, vi } from "vitest"
import type { ProviderBoard } from "@nessa/client/internal"
import { inMemoryIssues } from "../../adapters/in-memory/in-memory-issues"
import { watchProviderReview } from "./watch-provider-review"

function fixture() {
  const board: ProviderBoard = {
    sourceRevision: 4,
    more: false,
    issues: [
      {
        issueId: "first",
        title: "issue",
        native: "Pending",
        labels: [],
        status: "review",
        reviews: [
          {
            title: "One",
            lifecycle: "open",
            revisionCount: 1,
            snapshotId: "bound-v1",
            revisions: [{ files: [] }],
          },
        ],
      },
    ],
  }
  let now = 0
  const waits = new Map<number, () => void>()
  const timers = {
    now: () => now,
    after: (delay: number, run: () => void) => {
      const at = now + delay
      waits.set(at, run)
      return () => {
        waits.delete(at)
      }
    },
  }
  const read = vi.fn(async () => board)
  const gateway = { ...inMemoryIssues(), providerBoard: read }
  const withdraw = vi.fn()
  const close = watchProviderReview(
    timers,
    () => gateway,
    "personal",
    board,
    { reviews: "first" },
    withdraw,
  )
  const tick = async (at: number) => {
    now = at
    const run = waits.get(at)
    waits.delete(at)
    run?.()
    await Promise.resolve()
  }
  return { board, read, withdraw, close, tick, waits }
}

describe("visible provider review", () => {
  it("rechecks the same issue without polling and withdraws after revocation", async () => {
    const f = fixture()
    await f.tick(5000)
    expect(f.read).toHaveBeenCalledWith("personal", 4, false, { reviews: "first" })
    expect(f.withdraw).not.toHaveBeenCalled()
    f.read.mockRejectedValueOnce(new Error())
    await f.tick(10000)
    expect(f.withdraw).toHaveBeenCalledTimes(1)
    expect(f.waits.size).toBe(0)
  })
  it("does not substitute a different version with the same title", async () => {
    const f = fixture()
    const next = structuredClone(f.board)
    next.issues[0]!.reviews![0]!.snapshotId = "bound-v2"
    f.read.mockResolvedValueOnce(next)
    await f.tick(5000)
    expect(f.withdraw).toHaveBeenCalledTimes(1)
  })
  it("expires on a stalled check and ignores late success", async () => {
    const f = fixture()
    let finish!: (value: ProviderBoard) => void
    f.read.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          finish = resolve
        }),
    )
    await f.tick(5000)
    await f.tick(10000)
    finish(f.board)
    await Promise.resolve()
    expect(f.withdraw).toHaveBeenCalledTimes(1)
    expect(f.waits.size).toBe(0)
  })
  it("ignores a previous check after dismissal", async () => {
    const f = fixture()
    f.read.mockRejectedValueOnce(new Error())
    const checking = f.tick(5000)
    f.close()
    await checking
    expect(f.withdraw).not.toHaveBeenCalled()
    expect(f.waits.size).toBe(0)
  })
})
