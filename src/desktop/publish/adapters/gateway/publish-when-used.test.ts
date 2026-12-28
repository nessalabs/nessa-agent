import { describe, expect, it, vi } from "vitest"
import type { PublishSource } from "../../application/ports"
import { publishWhenUsed } from "./publish-when-used"

function connection() {
  const listeners = new Set<() => void>()
  const source = {
    pages: vi.fn(async () => ({ pages: [] })),
    follow: vi.fn((changed: () => void) => {
      listeners.add(changed)
      return () => listeners.delete(changed)
    }),
  }
  return { source: source as unknown as PublishSource, listeners }
}

describe("the connection to publishing", () => {
  it("[CLOUDUI-012|test|connection-loads-when-used] is loaded once, by the first question asked of it", async () => {
    const { source } = connection()
    const load = vi.fn(async () => source)
    const publish = publishWhenUsed(load)
    const stop = publish.follow(() => {})
    expect(load).not.toHaveBeenCalled()
    await Promise.all([publish.pages("local"), publish.pages("local", "next")])
    expect(load).toHaveBeenCalledTimes(1)
    expect(source.pages).toHaveBeenLastCalledWith("local", "next")
    stop()
  })

  it("[CLOUDUI-012|test|connection-loads-when-used] tells of changes to those who followed before it was loaded, until they stop", async () => {
    const { source, listeners } = connection()
    const publish = publishWhenUsed(async () => source)
    const kept = vi.fn()
    const stopKept = publish.follow(kept)
    publish.follow(vi.fn())()
    await publish.pages("local")
    const later = vi.fn()
    const stopLater = publish.follow(later)
    expect([...listeners]).toEqual([kept, later])
    stopKept()
    stopLater()
    expect(listeners.size).toBe(0)
  })

  it("[CLOUDUI-012|test|connection-loads-when-used] reads as offline when it cannot be loaded, and is loaded again on the next try", async () => {
    const { source, listeners } = connection()
    const load = vi
      .fn<() => Promise<PublishSource>>()
      .mockRejectedValueOnce(new Error("chunk"))
      .mockResolvedValue(source)
    const publish = publishWhenUsed(load)
    const changed = vi.fn()
    publish.follow(changed)
    await expect(publish.pages("local")).rejects.toMatchObject({
      refusal: { kind: "offline" },
    })
    await expect(publish.pages("local")).resolves.toEqual({ pages: [] })
    expect([...listeners]).toEqual([changed])
  })
})
