import { describe, expect, it, vi } from "vitest"
import { BrowserForwards } from "./browser-forwards"

const pending = () => new Promise<void>(() => {})
describe("cloud browser addresses", () => {
  it("shares a pending port and preserves its URL across a local collision", async () => {
    const release = vi.fn()
    const acquire = vi.fn(async () => ({ localPort: 49202, release, closed: pending() }))
    const forwards = new BrowserForwards({ acquire })
    const address = "http://localhost:3000/a?q=1#chart"
    const mapped = "http://127.0.0.1:49202/a?q=1#chart"
    expect(
      await Promise.all([forwards.resolve(address), forwards.resolve(address)]),
    ).toEqual([mapped, mapped])
    expect(await forwards.resolve(mapped)).toBe(mapped)
    expect(forwards.cloudAddress(mapped)).toBe(address)
    expect(forwards.cloudAddress("http://127.0.0.1:8080/")).toBe("http://127.0.0.1:8080/")
    expect(forwards.cloudAddress("https://example.com/")).toBeNull()
    expect(acquire).toHaveBeenCalledTimes(1)
    forwards.close()
    expect(release).toHaveBeenCalledTimes(1)
  })
  it("releases an acquisition that completed after its host unmounted", async () => {
    const release = vi.fn()
    const forwards = new BrowserForwards({
      acquire: async () => ({ localPort: 3000, release, closed: pending() }),
    })
    const result = forwards.resolve("http://localhost:3000/")
    forwards.close()
    await expect(result).rejects.toThrow("closed")
    expect(release).toHaveBeenCalledOnce()
  })
  it("reconnects the original remote port after its listener closes", async () => {
    let disconnect!: () => void
    const closed = new Promise<void>((resolve) => {
      disconnect = resolve
    })
    const acquire = vi
      .fn()
      .mockResolvedValueOnce({ localPort: 49001, closed, release: vi.fn() })
      .mockResolvedValueOnce({ localPort: 49002, closed: pending(), release: vi.fn() })
    const notify = vi.fn()
    const owner = new BrowserForwards({ acquire }, notify)
    const old = await owner.resolve("http://localhost:3000/path")
    disconnect()
    await closed
    expect(notify).toHaveBeenCalledWith(49001)
    expect(await owner.resolve(old)).toBe("http://127.0.0.1:49002/path")
    expect(acquire.mock.calls).toEqual([[3000], [3000]])
    owner.close()
  })
})
