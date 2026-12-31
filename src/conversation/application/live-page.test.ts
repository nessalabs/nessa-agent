import { expect, it } from "vitest"

import { createLivePage, type DrawAnswer } from "./live-page"

type Waiting = { mount: number; name: string; answer: (answer: DrawAnswer) => void }

function stage(stopped: string[] = []) {
  const waiting: Waiting[] = []
  const watched: { mount: number; name: string }[] = []
  let most = 0
  const page = createLivePage(
    {
      draw: (mount, name) =>
        new Promise((resolve) =>
          waiting.push({
            mount,
            name,
            answer: (answer) => {
              if (answer === "drawn") watched.push({ mount, name })
              most = Math.max(most, watched.length)
              resolve(answer)
            },
          }),
        ),
      gone: (mount) => {
        const at = watched.findIndex((page) => page.mount === mount)
        if (at < 0) throw new Error("the host never watched this page")
        watched.splice(at, 1)
      },
      tryAgain: () => undefined,
    },
    stopped,
  )
  return { page, waiting, watched, most: () => most }
}

const settled = () => new Promise<void>((resolve) => setTimeout(resolve))

const names = ["a", "b"] as const
const steps = [
  "open a",
  "open b",
  "close a",
  "close b",
  "drawn",
  "stopped",
  "refused",
  "left",
  "away a",
  "again a",
] as const

async function play(taken: readonly (typeof steps)[number][]) {
  const { page, waiting, watched, most } = stage()
  const onScreen: number[] = []
  for (const step of taken) {
    const [verb, name = "a"] = step.split(" ")
    if (verb === "open") page.open(name)
    else if (verb === "close") page.close(name)
    else if (verb === "away") page.away(name)
    else if (verb === "again") page.tryAgain(name)
    else if (verb === "left") {
      const mount = onScreen.pop()
      if (mount === undefined) return false
      page.left(mount)
    } else {
      const next = waiting.shift()
      if (!next) return false
      next.answer(verb as DrawAnswer)
      await Promise.resolve()
      await Promise.resolve()
    }
    for (const each of names) {
      const standing = page.standing(each)
      if (standing.kind !== "shown") continue
      expect(watched, taken.join(", ")).toEqual([{ mount: standing.mount, name: each }])
      if (!onScreen.includes(standing.mount)) onScreen.push(standing.mount)
    }
    expect(onScreen.length, taken.join(", ")).toBeLessThanOrEqual(1)
    for (const mount of onScreen)
      expect(
        watched.map((each) => each.mount),
        taken.join(", "),
      ).toContain(mount)
  }
  expect(most()).toBeLessThanOrEqual(1)
  return true
}

it("draws a page only while the host watches it, one at a time, in every order (PANELWATCH-001)", async () => {
  let level: (typeof steps)[number][][] = [[]]
  let played = 0
  for (let depth = 0; depth < 5; depth += 1) {
    const next: (typeof steps)[number][][] = []
    for (const taken of level)
      for (const step of steps) {
        const longer = [...taken, step]
        if (!(await play(longer))) continue
        played += 1
        next.push(longer)
      }
    level = next
  }
  expect(played).toBeGreaterThan(1_000)
})

it("leaves a page that stopped alone until the person asks (PANELWATCH-003)", async () => {
  const { page, waiting } = stage(["a"])
  page.open("a")
  expect(page.standing("a").kind).toBe("stopped")
  expect(waiting).toEqual([])
  page.tryAgain("a")
  expect(page.standing("a").kind).toBe("opening")
  waiting[0]?.answer("drawn")
  await settled()
  expect(page.standing("a")).toEqual({ kind: "shown", mount: 1 })
})

it("shows the newest card by itself, and again when the person comes back to it (CHATVIEW-022)", async () => {
  const { page, waiting } = stage()
  page.offer("a")
  page.offer("b")
  waiting[0]?.answer("drawn")
  await settled()
  waiting[1]?.answer("drawn")
  await settled()
  expect(page.standing("b")).toEqual({ kind: "shown", mount: 2 })
  page.offer("a")
  expect(page.standing("a").kind).toBe("closed")
  page.left(2)
  page.offer("a")
  expect(page.standing("a").kind).toBe("closed")
  page.offer("b")
  expect(page.standing("b").kind).toBe("opening")
  page.away("b")
  expect(page.standing("b").kind).toBe("closed")
  page.open("a")
  page.offer("b")
  expect(page.standing("a").kind).toBe("opening")
})
