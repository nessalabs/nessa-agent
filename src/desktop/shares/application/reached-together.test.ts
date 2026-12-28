import { describe, expect, it, vi } from "vitest"
import type { Reached } from "../model/reached"
import { readCount, type ReachedGateways } from "./reached-gateways"
import { reachedTogether } from "./reached-together"

function part(gatewayKey: string) {
  let held: Reached = new Map([[gatewayKey, { gatewayKey } as never]])
  const heard = new Set<() => void>()
  const gateways = {
    read: vi.fn(),
    reached: () => held,
    asked: () => 0,
    entries: () => [{ gatewayKey } as never],
    subscribe: (listener: () => void) => {
      heard.add(listener)
      return () => heard.delete(listener)
    },
    onOrganizations: () => () => {},
    setCandidates: vi.fn(),
    stop: vi.fn(async () => {}),
  } satisfies ReachedGateways<unknown>
  return {
    gateways,
    heard,
    change: () => {
      held = new Map(held)
      for (const listener of heard) listener()
    },
  }
}

describe("two ways of reaching gateways, as one", () => {
  it("[VISIT-017|test|visited-and-reached-are-one-list] holds what each holds, and the same value until one changes", () => {
    const [bridged, visited] = [part("k"), part("globex")]
    const all = reachedTogether([bridged.gateways, visited.gateways], readCount())
    const first = all.reached()
    expect([...first.keys()]).toEqual(["k", "globex"])
    expect(all.entries().map((each) => each.gatewayKey)).toEqual(["k", "globex"])
    expect(all.reached()).toBe(first)
    const listener = vi.fn()
    const off = all.subscribe(listener)
    visited.change()
    expect(listener).toHaveBeenCalledTimes(1)
    expect(all.reached()).not.toBe(first)
    off()
    expect(bridged.heard.size + visited.heard.size).toBe(0)
  })

  it("reads, names and stops both, and counts their reads as one", async () => {
    const [bridged, visited] = [part("k"), part("globex")]
    const count = readCount()
    const all = reachedTogether([bridged.gateways, visited.gateways], count)
    all.read(2)
    all.setCandidates?.(undefined)
    await all.stop()
    for (const { gateways } of [bridged, visited]) {
      expect(gateways.read).toHaveBeenCalledWith(2)
      expect(gateways.setCandidates).toHaveBeenCalledTimes(1)
      expect(gateways.stop).toHaveBeenCalledTimes(1)
    }
    expect([count.next(), count.next(), all.asked()]).toEqual([1, 2, 2])
  })
})
