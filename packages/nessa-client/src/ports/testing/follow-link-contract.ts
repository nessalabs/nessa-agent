import { describe, expect, it } from "vitest"
import type { Ending, Part } from "../../domain/model/follow.js"
import type { FollowHeard, FollowLink } from "../follow-link.js"

export type FollowLinkHarness = () => {
  link: FollowLink<number, unknown>
  down(): void
  up(): void
  closeForGood(): void
  opened(): readonly (string | undefined)[]
  serves(): number
  answer(): void
  tell(part: Part<number>, open?: number): void
  end(ending: Ending<{ readonly code: string }>, open?: number): void
  waitTooLong(): Promise<void>
}

function ear() {
  const said: unknown[] = []
  const heard: FollowHeard<number, unknown> = {
    part: (part) => said.push(part),
    ended: (ending) =>
      said.push(
        ending.again
          ? `again ${ending.code ?? ""}`
          : `refused ${(ending.refusal as { code: string }).code}`,
      ),
    unanswered: () => said.push("unanswered"),
  }
  return { said, heard }
}

export function followLinkContract(name: string, make: FollowLinkHarness): void {
  describe(`[FOLLOW-024|test|real-and-pretend-link] ${name} keeps the follow link's contract`, () => {
    const watching = (harness = make()) => {
      const news: string[] = []
      const stop = harness.link.watch({
        connected: (up) => news.push(up ? "up" : "down"),
        gone: () => news.push("gone"),
      })
      return { ...harness, news, stop }
    }

    it("tells at once whether it is up, then each change, until nobody watches", () => {
      const { news, down, up, stop } = watching()
      expect(news).toEqual(["up"])
      down()
      up()
      expect(news).toEqual(["up", "down", "up"])
      stop()
      down()
      expect(news).toEqual(["up", "down", "up"])
    })

    it("tells once that the connection is gone for good", () => {
      const { news, closeForGood } = watching()
      closeForGood()
      expect(news.filter((said) => said === "gone")).toHaveLength(1)
      expect(news.at(-1)).toBe("gone")
    })

    it("tells who starts to watch too late that it is gone", () => {
      const harness = make()
      harness.closeForGood()
      expect(watching(harness).news).toEqual(["gone"])
    })

    it("asks to go on after the place it was given", () => {
      const { link, opened } = watching()
      link.open(1, undefined, ear().heard)
      link.open(2, "place", ear().heard)
      expect(opened()).toEqual([undefined, "place"])
    })

    it("tells parts in order, also before the answer, and an ending last", () => {
      const { link, tell, end, answer } = watching()
      const { said, heard } = ear()
      link.open(1, undefined, heard)
      tell({ change: 1, whole: true, more: true })
      answer()
      tell({ change: 2, place: "2" })
      tell({ place: "3" })
      end({ again: true, code: "busy" })
      tell({ change: 4 })
      end({ again: true })
      expect(said).toEqual([
        { change: 1, whole: true, more: true },
        { change: 2, place: "2" },
        { place: "3" },
        "again busy",
      ])
    })

    it("tells a refusal with its code", () => {
      const { link, end, serves } = watching()
      const { said, heard } = ear()
      link.open(1, undefined, heard)
      end({ again: false, refusal: { code: "not_allowed" } })
      expect(said).toEqual(["refused not_allowed"])
      expect(serves()).toBe(0)
    })

    it("keeps two follows apart", () => {
      const { link, tell, end } = watching()
      const [one, other] = [ear(), ear()]
      link.open(1, undefined, one.heard)
      link.open(2, undefined, other.heard)
      tell({ change: 1 }, 0)
      tell({ change: 2 }, 1)
      end({ again: true }, 0)
      tell({ change: 3 }, 1)
      expect(one.said).toEqual([{ change: 1 }, "again "])
      expect(other.said).toEqual([{ change: 2 }, { change: 3 }])
    })

    it("frees the gateway's place with a stop, and hears nothing after", () => {
      const { link, tell, serves, stop } = watching()
      const { said, heard } = ear()
      link.open(1, undefined, heard)
      expect(serves()).toBe(1)
      stop()
      link.stop(1)
      expect(serves()).toBe(0)
      tell({ change: 1 })
      expect(said).toEqual([])
    })

    it("hears nothing of an open from before the connection was lost", async () => {
      const { link, down, up, tell, waitTooLong } = watching()
      const { said, heard } = ear()
      link.open(1, undefined, heard)
      down()
      up()
      tell({ change: 1 })
      await waitTooLong()
      expect(said).toEqual([])
    })

    it("gives an open one time limit, that an answer ends", async () => {
      const { link, answer, serves, waitTooLong } = watching()
      const [one, other] = [ear(), ear()]
      link.open(1, undefined, one.heard)
      await waitTooLong()
      await waitTooLong()
      expect(one.said).toEqual(["unanswered"])
      expect(serves()).toBe(0)
      link.stop(1)
      link.open(2, undefined, other.heard)
      answer()
      await waitTooLong()
      expect(other.said).toEqual([])
    })
  })
}
