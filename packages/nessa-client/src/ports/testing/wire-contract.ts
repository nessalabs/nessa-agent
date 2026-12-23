import { describe, expect, it, vi } from "vitest"
import type { Wire } from "../wire.js"

export type FarEnd = {
  accept(): Promise<void>
  refuse(): Promise<void>
  received(): readonly string[]
  say(text: string): void
  drop(code: number, reason: string): void
}

export type WireHarness = () => Promise<{ wire: Wire; far: FarEnd }>

const settled = (check: () => void) => vi.waitFor(check, { timeout: 2_000, interval: 2 })

export function wireContract(name: string, make: WireHarness): void {
  describe(`${name} keeps the wire's contract`, () => {
    async function listening() {
      const { wire, far } = await make()
      const heard: string[] = []
      const closed: { code: number; reason: string }[] = []
      wire.listen({
        text: (raw) => heard.push(raw),
        closed: (code, reason) => closed.push({ code, reason }),
      })
      return { wire, far, heard, closed }
    }

    async function opened() {
      const made = await listening()
      const opening = made.wire.opened()
      await made.far.accept()
      await opening
      return made
    }

    it("is not open and takes nothing until the other end accepts", async () => {
      const { wire, far } = await listening()
      expect(wire.isOpen).toBe(false)
      expect(() => wire.send("early")).toThrow()
      const opening = wire.opened()
      await far.accept()
      await opening
      expect(wire.isOpen).toBe(true)
      await expect(wire.opened()).resolves.toBeUndefined()
      wire.send("first")
      await settled(() => expect(far.received()).toEqual(["first"]))
      wire.close()
    })

    it("carries text both ways, whole and in order", async () => {
      const { wire, far, heard } = await opened()
      const texts = ["one", '{"two":"é漢🙂"}', "x".repeat(100_000), ""]
      for (const text of texts) {
        wire.send(text)
        far.say(text)
      }
      await settled(() => expect(far.received()).toEqual(texts))
      await settled(() => expect(heard).toEqual(texts))
      wire.close()
    })

    it("says once why the other end closed, and then takes nothing", async () => {
      const { wire, far, closed } = await opened()
      far.drop(4010, "try again")
      await settled(() => expect(closed).toEqual([{ code: 4010, reason: "try again" }]))
      expect(wire.isOpen).toBe(false)
      expect(() => wire.send("late")).toThrow()
      wire.close()
      await new Promise((resolve) => setImmediate(resolve))
      expect(closed).toHaveLength(1)
    })

    it("takes nothing from the moment it is closed here, however often", async () => {
      const { wire, far, closed } = await opened()
      wire.close()
      wire.close()
      expect(wire.isOpen).toBe(false)
      expect(() => wire.send("late")).toThrow()
      await settled(() => expect(closed).toHaveLength(1))
      expect(far.received()).toEqual([])
    })

    it("ends a wait for opening when the other end refuses", async () => {
      const { wire, far, closed } = await listening()
      const opening = wire.opened()
      const refused = expect(opening).rejects.toBeInstanceOf(Error)
      await far.refuse()
      await refused
      expect(wire.isOpen).toBe(false)
      await settled(() => expect(closed).toHaveLength(1))
    })

    it("ends a wait for opening when the caller stops it or closes", async () => {
      const { wire, closed } = await listening()
      const gone = new AbortController()
      gone.abort()
      await expect(wire.opened(gone.signal)).rejects.toBeInstanceOf(Error)
      const later = new AbortController()
      const stopped = expect(wire.opened(later.signal)).rejects.toBeInstanceOf(Error)
      later.abort()
      await stopped
      const closing = expect(wire.opened()).rejects.toBeInstanceOf(Error)
      wire.close()
      await closing
      await settled(() => expect(closed).toHaveLength(1))
    })
  })
}
