import { expect, it, vi } from "vitest"
import { FRAME_MS, runPicture } from "./run-picture"

type Step = "seen" | "left" | "calm" | "lively" | "lost" | "frame" | "aim" | "refuse"
const steps: readonly Step[] = [
  "seen",
  "left",
  "calm",
  "lively",
  "lost",
  "frame",
  "aim",
  "refuse",
]

function world() {
  const frames = new Set<(nowMs: number) => void>()
  const held = new Map<object, () => void>()
  let now = 0
  let refuses = false
  let goal = 0
  let shown: readonly number[] | undefined
  const opened = vi.fn()
  const drawn = vi.fn()
  const picture = runPicture(
    {
      open: (lost) => {
        opened()
        if (refuses) return undefined
        const canvas = {
          draw: (_: number, at: readonly [number, number]) => {
            if (!held.has(canvas)) throw new Error("drew on a canvas that is gone")
            shown = at
            drawn()
          },
          free: () => void held.delete(canvas),
        }
        held.set(canvas, lost)
        shown = undefined
        return canvas
      },
      nextFrame: (draw) => {
        frames.add(draw)
        let isWaiting = true
        return () => {
          if (isWaiting) frames.delete(draw)
          isWaiting = false
        }
      },
    },
    [0, 0],
  )
  const frame = (ms = FRAME_MS) => {
    now += ms
    const due = [...frames]
    frames.clear()
    for (const draw of due) draw(now)
  }
  const take = (step: Step) => {
    if (step === "frame") frame()
    else if (step === "aim") picture.aim([(goal = 1 - goal), 0])
    else if (step === "refuse") refuses = !refuses
    else if (step === "lost") [...held.values()].at(-1)?.()
    else picture.tell(step)
  }
  return {
    take,
    frame,
    drawn,
    opened,
    refuses: () => refuses,
    goal: () => goal,
    shown: () => shown,
    held,
    frames,
  }
}

it("has at most one canvas and one loop, and none off screen, in every order (CHATVIEW-040)", () => {
  const depth = 6
  const path: Step[] = []
  let paths = 0
  const check = () => {
    const it = world()
    let isSeen = false
    let isCalm = false
    let failed = false
    for (const step of path) {
      const { size } = it.held
      if (step === "seen" && !isSeen) failed = it.refuses()
      if (step === "left") failed = false
      if (step === "lost" && size) failed = true
      if (step === "seen") isSeen = true
      if (step === "left") isSeen = false
      if (step === "calm") isCalm = true
      if (step === "lively") isCalm = false
      it.take(step)
      const holds = isSeen && !failed
      if (it.held.size !== (holds ? 1 : 0)) throw new Error(`canvases: ${path.join()}`)
      if (it.frames.size !== (holds && !isCalm ? 1 : 0))
        throw new Error(`loops: ${path.join()}`)
      if (holds && isCalm && it.shown()?.[0] !== it.goal())
        throw new Error(`old picture: ${path.join()}`)
    }
    paths += 1
  }
  const walk = () => {
    if (path.length === depth) return check()
    for (const step of steps) {
      path.push(step)
      walk()
      path.pop()
    }
  }
  walk()
  expect(paths).toBe(steps.length ** depth)
}, 60_000)

it("draws 24 times a second on a faster screen, and moves to its aim (CHATVIEW-040)", () => {
  const { take, frame, drawn, shown } = world()
  take("seen")
  for (let each = 0; each < 120; each += 1) frame(1_000 / 120)
  expect(drawn.mock.calls.length).toBeGreaterThanOrEqual(22)
  expect(drawn.mock.calls.length).toBeLessThanOrEqual(26)
  take("aim")
  frame()
  expect(shown()?.[0]).toBeGreaterThan(0)
  expect(shown()?.[0]).toBeLessThan(0.5)
  for (let each = 0; each < 100; each += 1) frame()
  expect(shown()?.[0]).toBeCloseTo(1)
})
