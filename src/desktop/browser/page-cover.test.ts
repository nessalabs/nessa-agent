import { describe, expect, it } from "vitest"
import {
  coverImage,
  coverWork,
  holdsOverlay,
  liveCover,
  pageCover,
  pageHidden,
  stepCover,
  type PageCover,
  type PageCoverEvent,
} from "./page-cover"

function mulberry32(seed: number) {
  return () => {
    seed |= 0
    seed = (seed + 0x6d2b79f5) | 0
    let t = Math.imul(seed ^ (seed >>> 15), 1 | seed)
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

type World = {
  cover: PageCover
  generation: number
  over: boolean
  now: number
  native: "shown" | "hidden"
  snapshots: { ask: number; generation: number }[]
  places: { ask: number; tries: number; to: "shown" | "hidden" }[]
  painted: string | null
  pictures: Map<string, number>
}

function start(): World {
  return {
    cover: liveCover,
    generation: 0,
    over: false,
    now: 0,
    native: "shown",
    snapshots: [],
    places: [],
    painted: null,
    pictures: new Map(),
  }
}

function step(world: World, event: PageCoverEvent): void {
  world.cover = stepCover(world.cover, event)
  const work = coverWork(world.cover)
  if (work.kind === "snapshot" && !world.snapshots.some((each) => each.ask === work.ask))
    world.snapshots.push({ ask: work.ask, generation: world.generation })
  if (
    work.kind === "hide" &&
    !world.places.some(
      (each) =>
        each.ask === work.ask && each.tries === work.tries && each.to === "hidden",
    )
  )
    world.places.push({ ask: work.ask, tries: work.tries, to: "hidden" })
  if (
    work.kind === "show" &&
    !world.places.some(
      (each) => each.ask === work.ask && each.tries === work.tries && each.to === "shown",
    )
  )
    world.places.push({ ask: work.ask, tries: work.tries, to: "shown" })
  const image = coverImage(world.cover)
  if (image !== world.painted) world.painted = null
}

function act(world: World, random: () => number): void {
  const pick = Math.floor(random() * 9)
  world.now += Math.floor(random() * 400)
  switch (pick) {
    case 0:
      world.over = !world.over
      step(world, {
        kind: "over",
        over: world.over,
        generation: world.generation,
        now: world.now,
      })
      return
    case 1:
      step(world, {
        kind: "over",
        over: world.over,
        generation: world.generation,
        now: world.now,
      })
      return
    case 2:
      world.generation++
      step(world, { kind: "moved", generation: world.generation })
      return
    case 3: {
      const flight = world.snapshots.shift()
      if (!flight) return
      const image = `p${flight.ask}`
      world.pictures.set(image, flight.generation)
      if (random() < 0.15) step(world, { kind: "failed", ask: flight.ask })
      else
        step(world, {
          kind: "pictured",
          ask: flight.ask,
          generation: flight.generation,
          image,
          now: world.now,
        })
      return
    }
    case 4: {
      const image = coverImage(world.cover)
      if (image && world.cover.kind === "painting") {
        world.painted = image
        step(world, { kind: "painted", ask: world.cover.ask })
      }
      return
    }
    case 5: {
      const place = world.places.shift()
      if (!place) return
      if (random() < 0.2) {
        step(world, {
          kind: "refused",
          work: place.to === "hidden" ? "hide" : "show",
          ask: place.ask,
          tries: place.tries,
        })
        return
      }
      world.native = place.to
      step(
        world,
        place.to === "shown"
          ? { kind: "shown", ask: place.ask, generation: world.generation }
          : { kind: "hidden", ask: place.ask },
      )
      return
    }
    case 6:
      step(world, { kind: "prepare", generation: world.generation })
      return
    case 7:
      if (random() < 0.05) {
        if (world.cover.kind !== "covered") world.native = "shown"
        world.places = []
        world.snapshots = []
        step(world, { kind: "reset" })
      }
      return
    default:
      return
  }
}

describe("the page under an overlay", () => {
  it("over random runs: the page is never hidden with nothing painted in its place, unless no picture could be taken", () => {
    for (let seed = 1; seed <= 600; seed++) {
      const random = mulberry32(seed)
      const world = start()
      for (let at = 0; at < 120; at++) {
        act(world, random)
        const cover = world.cover
        const bare =
          cover.kind === "bare" || (cover.kind === "revealing" && cover.picture === null)
        if (world.native === "hidden" && !bare) expect(world.painted).not.toBeNull()
        if (cover.kind === "covered") expect(world.native).toBe("hidden")
        if (pageHidden(cover)) expect(holdsOverlay(cover)).toBe(false)
      }
    }
  })

  it("over random runs: an overlay is let through only once the page is off screen", () => {
    for (let seed = 1; seed <= 600; seed++) {
      const random = mulberry32(seed)
      const world = start()
      for (let at = 0; at < 120; at++) {
        act(world, random)
        const told = !(
          world.cover.kind === "live" ||
          (world.cover.kind === "asking" && world.cover.ahead)
        )
        if (world.over && told && !holdsOverlay(world.cover))
          expect(world.native, `seed ${seed} step ${at}`).toBe("hidden")
      }
    }
  })

  it("over random runs: a picture being painted is of the page's current document and from the latest request", () => {
    for (let seed = 1; seed <= 600; seed++) {
      const random = mulberry32(seed)
      const world = start()
      for (let at = 0; at < 120; at++) {
        act(world, random)
        const cover = world.cover
        if (cover.kind === "painting") {
          expect(cover.picture.generation).toBe(world.generation)
          expect(world.pictures.get(cover.picture.image)).toBe(world.generation)
        }
      }
    }
  })

  it("shows the page again before it takes the picture away", () => {
    let cover: PageCover = liveCover
    cover = stepCover(cover, { kind: "over", over: true, generation: 0, now: 0 })
    expect(coverWork(cover)).toEqual({ kind: "snapshot", ask: 1 })
    expect(holdsOverlay(cover)).toBe(true)
    cover = stepCover(cover, {
      kind: "pictured",
      ask: 1,
      generation: 0,
      image: "a",
      now: 10,
    })
    expect(coverImage(cover)).toBe("a")
    expect(coverWork(cover)).toEqual({ kind: "none" })
    cover = stepCover(cover, { kind: "painted", ask: 1 })
    expect(coverWork(cover)).toEqual({ kind: "hide", ask: 1, tries: 0 })
    cover = stepCover(cover, { kind: "hidden", ask: 1 })
    expect(cover.kind).toBe("covered")
    expect(holdsOverlay(cover)).toBe(false)
    cover = stepCover(cover, { kind: "over", over: false, generation: 0, now: 20 })
    expect(coverWork(cover)).toEqual({ kind: "show", ask: 1, tries: 0 })
    expect(coverImage(cover)).toBe("a")
    cover = stepCover(cover, { kind: "shown", ask: 1, generation: 0 })
    expect(cover).toEqual({ kind: "live", ask: 1, ready: null })
    expect(coverImage(cover)).toBeNull()
  })

  it("uses a picture taken ahead when it is recent and of the same document", () => {
    let cover = stepCover(liveCover, { kind: "prepare", generation: 3 })
    expect(holdsOverlay(cover)).toBe(false)
    cover = stepCover(cover, {
      kind: "pictured",
      ask: 1,
      generation: 3,
      image: "a",
      now: 0,
    })
    expect(cover.kind).toBe("live")
    const fresh = stepCover(cover, { kind: "over", over: true, generation: 3, now: 100 })
    expect(fresh.kind).toBe("painting")
    const old = stepCover(cover, {
      kind: "over",
      over: true,
      generation: 3,
      now: pageCover.readyMs,
    })
    expect(old.kind).toBe("asking")
    const moved = stepCover(cover, { kind: "over", over: true, generation: 4, now: 100 })
    expect(moved.kind).toBe("asking")
  })

  it("drops a reply to an older request or of an older document", () => {
    let cover = stepCover(liveCover, { kind: "over", over: true, generation: 0, now: 0 })
    cover = stepCover(cover, { kind: "moved", generation: 1 })
    expect(cover).toMatchObject({ kind: "asking", ask: 2, generation: 1 })
    expect(
      stepCover(cover, { kind: "pictured", ask: 1, generation: 0, image: "old", now: 0 }),
    ).toBe(cover)
    expect(
      stepCover(cover, { kind: "pictured", ask: 2, generation: 0, image: "old", now: 0 }),
    ).toBe(cover)
  })

  it("hides the page bare when no picture can be taken, and lets the overlay through only then", () => {
    let cover = stepCover(liveCover, { kind: "over", over: true, generation: 0, now: 0 })
    cover = stepCover(cover, { kind: "failed", ask: 1 })
    expect(coverWork(cover)).toEqual({ kind: "hide", ask: 1, tries: 0 })
    expect(holdsOverlay(cover)).toBe(true)
    cover = stepCover(cover, { kind: "hidden", ask: 1 })
    expect(holdsOverlay(cover)).toBe(false)
    expect(pageHidden(cover)).toBe(true)
  })
})

describe("stepCover, late and failed paints", () => {
  it("a paint report from an earlier image of a reused picture does not hide the page", () => {
    let cover: PageCover = liveCover
    cover = stepCover(cover, { kind: "over", over: true, generation: 0, now: 0 })
    cover = stepCover(cover, {
      kind: "pictured",
      ask: 1,
      generation: 0,
      image: "a",
      now: 10,
    })
    cover = stepCover(cover, { kind: "over", over: false, generation: 0, now: 20 })
    expect(cover.kind).toBe("live")
    cover = stepCover(cover, { kind: "over", over: true, generation: 0, now: 30 })
    expect(cover).toMatchObject({ kind: "painting", ask: 2 })
    expect(coverImage(cover)).toBe("a")
    expect(stepCover(cover, { kind: "painted", ask: 1 })).toBe(cover)
    expect(stepCover(cover, { kind: "painted", ask: 2 }).kind).toBe("hiding")
  })

  it("a picture that cannot be drawn hides the page bare, and the overlay is let through", () => {
    let cover: PageCover = liveCover
    cover = stepCover(cover, { kind: "over", over: true, generation: 0, now: 0 })
    cover = stepCover(cover, {
      kind: "pictured",
      ask: 1,
      generation: 0,
      image: "a",
      now: 10,
    })
    cover = stepCover(cover, { kind: "failed", ask: 1 })
    expect(cover).toEqual({ kind: "bare", ask: 1, tries: 0, hidden: false })
    expect(coverWork(cover)).toEqual({ kind: "hide", ask: 1, tries: 0 })
    cover = stepCover(cover, { kind: "hidden", ask: 1 })
    expect(holdsOverlay(cover)).toBe(false)
  })

  it("a refused place keeps the picture and the held overlay, and asks again", () => {
    let cover: PageCover = liveCover
    cover = stepCover(cover, { kind: "over", over: true, generation: 0, now: 0 })
    cover = stepCover(cover, {
      kind: "pictured",
      ask: 1,
      generation: 0,
      image: "a",
      now: 10,
    })
    cover = stepCover(cover, { kind: "painted", ask: 1 })
    expect(coverWork(cover)).toEqual({ kind: "hide", ask: 1, tries: 0 })
    cover = stepCover(cover, { kind: "refused", work: "hide", ask: 1, tries: 0 })
    expect(cover.kind).toBe("hiding")
    expect(holdsOverlay(cover)).toBe(true)
    expect(coverWork(cover)).toEqual({ kind: "hide", ask: 1, tries: 1 })
    expect(stepCover(cover, { kind: "refused", work: "hide", ask: 1, tries: 0 })).toBe(
      cover,
    )
    cover = stepCover(cover, { kind: "hidden", ask: 1 })
    cover = stepCover(cover, { kind: "over", over: false, generation: 0, now: 20 })
    expect(coverWork(cover)).toEqual({ kind: "show", ask: 1, tries: 0 })
    expect(stepCover(cover, { kind: "refused", work: "hide", ask: 1, tries: 0 })).toBe(
      cover,
    )
    cover = stepCover(cover, { kind: "refused", work: "show", ask: 1, tries: 0 })
    expect(cover.kind).toBe("revealing")
    expect(coverImage(cover)).toBe("a")
    expect(pageHidden(cover)).toBe(false)
    expect(coverWork(cover)).toEqual({ kind: "show", ask: 1, tries: 1 })
    cover = stepCover(cover, { kind: "shown", ask: 1, generation: 0 })
    expect(cover.kind).toBe("live")
  })
})

it("[POPWIN-001|unit|tab-returns] a covered page keeps its picture while its tab is behind another", () => {
  const picture = { ask: 1, generation: 0, image: "p1", at: 0 }
  const covered: PageCover = { kind: "covered", ask: 1, picture }
  expect(stepCover(covered, { kind: "reset" })).toBe(covered)
  expect(
    stepCover({ kind: "hiding", ask: 1, tries: 0, picture }, { kind: "reset" }),
  ).toEqual({ kind: "live", ask: 2, ready: null })
})
