import { describe, expect, it, vi } from "vitest"
import { CloudRefused, mayHaveHappened, type CloudRefusal } from "../model/refusal"
import { heldSource } from "./held-source"

function world() {
  let value = "first"
  let reads = 0
  let refusal: CloudRefusal | undefined
  let made = 0
  const waiting: (() => void)[] = []
  const listeners = new Set<() => void>()
  let holds = false
  const source = heldSource<string, string>({
    read: async () => {
      reads += 1
      const read = value
      if (holds) await new Promise<void>((resolve) => waiting.push(resolve))
      return read
    },
    change: async (_id, change) => {
      if (!refusal || mayHaveHappened(refusal)) value = change
      if (refusal) throw new CloudRefused(refusal)
    },
    follow: (changed) => {
      listeners.add(changed)
      return () => listeners.delete(changed)
    },
    newId: () => `press-${(made += 1)}`,
  })
  const shown = () => {
    const { read } = source.view()
    return read.kind === "read" ? read.value : read.kind
  }
  return {
    source,
    shown,
    reads: () => reads,
    set: (next: string) => (value = next),
    refuse: (next?: CloudRefusal) => (refusal = next),
    hold: () => (holds = true),
    letGo: () => {
      holds = false
      for (const go of waiting.splice(0)) go()
    },
    tell: () => listeners.forEach((listener) => listener()),
  }
}

const turns = () => new Promise((resolve) => setTimeout(resolve, 0))

describe("a held source", () => {
  it("[CLOUDUI-002|test|reads-again-when-told] reads again when it hears of a change", async () => {
    const { source, shown, set, tell } = world()
    source.open()
    await turns()
    expect(shown()).toBe("first")
    set("second")
    tell()
    await turns()
    expect(shown()).toBe("second")
  })

  it("[CLOUDUI-004|test|reads-after-a-refusal] shows how things stand after a refusal and after it is put away", async () => {
    const { source, shown, set, refuse } = world()
    source.open()
    await turns()
    refuse({ kind: "unavailable" })
    source.send("second")
    await turns()
    expect(source.view().change.kind).toBe("unsure")
    expect(shown()).toBe("second")
    set("third")
    source.dismiss()
    await turns()
    expect(source.view().change.kind).toBe("none")
    expect(shown()).toBe("third")
    refuse({ kind: "paused" })
    set("fourth")
    source.send("fifth")
    await turns()
    expect(source.view().change.kind).toBe("refused")
    expect(shown()).toBe("fourth")
  })

  it("[CLOUDUI-001|test|offline-retry] a lost answer, a retry with no network and a last retry are one press", async () => {
    const { source, shown, refuse } = world()
    source.open()
    await turns()
    refuse({ kind: "unanswered" })
    source.send("second")
    await turns()
    refuse({ kind: "offline" })
    expect(source.retry()).toBe(true)
    await turns()
    const { change } = source.view()
    expect(change).toMatchObject({ kind: "unsure", id: "press-1" })
    expect(source.send("other")).toBe(false)
    refuse()
    expect(source.retry()).toBe(true)
    await turns()
    expect(source.view().change.kind).toBe("none")
    expect(shown()).toBe("second")
  })

  it("[CLOUDUI-003|test|opened-twice] is read and followed once until the last one closes it", () => {
    const read = vi.fn(async () => 1)
    const unfollow = vi.fn()
    const follow = vi.fn(() => unfollow)
    const held = heldSource({ read, follow, newId: () => "press" })
    const closeFirst = held.open()
    const closeSecond = held.open()
    closeFirst()
    expect(unfollow).not.toHaveBeenCalled()
    closeSecond()
    expect([read, follow, unfollow].map((each) => each.mock.calls.length)).toEqual([
      1, 1, 1,
    ])
  })

  it("[CLOUDUI-002|test|read-afresh] takes no read that began before it was asked to read afresh, and says so until a later one answers", async () => {
    const { source, shown, set, hold, letGo, reads } = world()
    source.open()
    await turns()
    expect(source.view().isOutdated).toBe(false)
    hold()
    source.reread()
    set("second")
    source.readAfresh()
    expect([shown(), source.view().isOutdated]).toEqual(["first", true])
    letGo()
    await turns()
    expect([shown(), source.view().isOutdated]).toEqual(["second", false])
    expect(reads()).toBe(3)
  })

  it("[CLOUDUI-003|test|closed-and-opened] takes no answer from before it was closed", async () => {
    const { source, shown, set, hold, letGo, tell, reads } = world()
    const close = source.open()
    await turns()
    hold()
    source.reread()
    close()
    const asked = reads()
    tell()
    source.reread()
    expect(reads()).toBe(asked)
    set("second")
    letGo()
    await turns()
    expect(shown()).not.toBe("first")
    source.open()
    await turns()
    expect(shown()).toBe("second")
  })
})
