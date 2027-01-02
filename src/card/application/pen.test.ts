import { expect, it } from "vitest"

import { noPen, penAt, type Pen, type PenWork } from "./pen"

const at = (x: number, y: number) => ({ x, y })
const path = (from: number, to: number) => ({
  from: at(from, 0),
  to: at(to, 0),
  length: Math.abs(to - from),
})
const still: PenWork = { paths: [], tip: null, mouse: at(0, 300), isWriting: true }

function watched(work: (now: number) => PenWork, until = 12_000) {
  const seen: ReturnType<typeof penAt>[] = []
  let pen: Pen = noPen
  for (let now = 0; now <= until; now += 16) {
    const shown = penAt(pen, work(now), now)
    pen = shown.pen
    seen.push(shown)
  }
  return seen
}

it("[ONSCREEN-042|test|from-the-mouse] the pointer starts at the person's mouse, draws every line in turn, and leaves", () => {
  const work = { ...still, paths: [path(100, 300), path(900, 500)], isWriting: false }
  const seen = watched(() => work)
  expect(seen[0]?.at).toEqual(at(0, 300))
  const order = seen.map(({ pen }) => pen.drawn)
  expect(order).toEqual([...order].sort())
  const starts = [0, 1].map((drawn) =>
    seen.find((shown) => shown.pen.drawn === drawn && shown.drawing > 0),
  )
  expect(starts.map((shown) => shown?.at)).toEqual([at(100, 0), at(900, 0)])
  const end = seen.at(-1)
  expect(end).toMatchObject({ at: null, opacity: 0, isDone: true, pen: { drawn: 2 } })
  for (let index = 1; index < seen.length; index += 1) {
    const [before, now] = [seen[index - 1], seen[index]]
    if (!before?.at || !now?.at || before.drawing || now.drawing) continue
    expect(Math.hypot(now.at.x - before.at.x, now.at.y - before.at.y)).toBeLessThan(100)
  }
})

it("[ONSCREEN-042|test|waits-for-the-next-line] it stays while more is written, and goes on with what comes", () => {
  const all = [path(0, 100), path(100, 200), path(200, 300)]
  const seen = watched((now) => ({
    ...still,
    paths: all.slice(0, Math.floor(now / 2_000)),
    isWriting: now < 9_000,
  }))
  const shownAt = (ms: number) => seen[Math.round(ms / 16)]
  expect(shownAt(1_000)).toMatchObject({ at: null, isDone: true })
  expect(shownAt(3_900)).toMatchObject({ at: at(100, 0), isDone: true, opacity: 1 })
  expect(shownAt(8_900)).toMatchObject({ at: at(300, 0), pen: { drawn: 3 } })
  expect(seen.at(-1)?.at).toBeNull()
})

it("[ONSCREEN-042|test|stands-at-the-spot] with a spot to point at it ends there and stays", () => {
  const seen = watched(() => ({
    ...still,
    paths: [path(100, 200)],
    tip: at(500, 500),
    isWriting: false,
  }))
  expect(seen.at(-1)).toMatchObject({ at: at(500, 500), opacity: 1, isDone: true })
})

it("[ONSCREEN-042|test|keeps-up] many lines at once don't keep the person waiting", () => {
  const paths = Array.from({ length: 60 }, (_, index) => path(index * 10, index * 10 + 9))
  const seen = watched(() => ({ ...still, paths, isWriting: false }))
  const done = seen.findIndex(({ pen }) => pen.drawn === 60)
  expect(done * 16).toBeLessThan(6_000)
})

it("[ONSCREEN-016|test|pen-leaves-too] it leaves when what it was drawing is taken away", () => {
  const seen = watched((now) => ({
    ...still,
    paths: now < 400 ? [path(0, 100), path(100, 900)] : [],
    isWriting: false,
  }))
  expect(seen.at(-1)).toMatchObject({ at: null, isDone: true })
})
