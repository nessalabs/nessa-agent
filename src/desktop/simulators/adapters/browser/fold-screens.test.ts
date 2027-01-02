// @vitest-environment jsdom
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { foldScreens } from "./fold-screens"

const shown = new WeakMap<HTMLCanvasElement, number>()
const lit = (light: number) => {
  const made = document.createElement("canvas")
  shown.set(made, light)
  return made
}
let now = 0

beforeEach(() => {
  now = 0
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockImplementation(function (
    this: HTMLCanvasElement,
  ) {
    return {
      clearRect: () => shown.set(this, 0),
      drawImage: (from: HTMLCanvasElement) => shown.set(this, shown.get(from) ?? 0),
      getImageData: () => ({
        data: new Uint8ClampedArray(16 * 16 * 4).fill(shown.get(this) ?? 0),
      }),
    } as never
  })
})
afterEach(() => vi.restoreAllMocks())

function phone() {
  const screens = foldScreens(() => now)
  const paint = (side: "outside" | "inside", ...lights: number[]) => {
    for (const light of lights) screens.paint(lit(light), side)
  }
  const light = (side: "outside" | "inside") => {
    const screen = screens.of(side)
    return screen && shown.get(screen)
  }
  const seen = () => [light("outside"), light("inside")]
  return { screens, paint, seen }
}

it("[SIMVIEW-014|test|keeps-its-picture] shows no fade while the phone bends, neither of the screen that goes out nor of the one that comes on", () => {
  const { screens, paint, seen } = phone()
  paint("outside", 240)
  screens.rest(false)
  paint("outside", 230, 150, 40, 0)
  paint("inside", 0, 90, 200)
  expect(seen()).toEqual([230, 200])
  paint("inside", 120, 0)
  paint("outside", 0, 100, 241)
  expect(seen()).toEqual([241, 200])
})

it("[SIMVIEW-014|test|keeps-its-picture] shows a screen that really is dark after a moment, and the newest picture at rest", () => {
  const { screens, paint, seen } = phone()
  paint("outside", 240)
  screens.rest(false)
  paint("outside", 30)
  expect(seen()[0]).toBe(240)
  now = 800
  paint("outside", 30)
  expect(seen()[0]).toBe(30)
  screens.rest(true)
  paint("outside", 200)
  screens.rest(false)
  paint("outside", 20)
  expect(seen()[0]).toBe(200)
  screens.rest(true)
  expect(seen()[0]).toBe(20)
  paint("outside", 10)
  expect(seen()[0]).toBe(10)
})

it("[SIMVIEW-014|test|keeps-its-picture] shows a dark screen after a moment also when no newer picture comes", () => {
  const { screens, paint, seen } = phone()
  paint("outside", 240)
  screens.rest(false)
  paint("outside", 20)
  now = 600
  screens.look()
  expect(seen()[0]).toBe(240)
  now = 800
  screens.look()
  expect(seen()[0]).toBe(20)
  for (const light of [31, 26, 80]) {
    paint("outside", light)
    expect(seen()[0]).toBe(light)
  }
})

it("[SIMVIEW-014|test|sharp] draws a screen as large as it is seen, and tells each time it changed", () => {
  const { screens } = phone()
  const told: string[] = []
  const ends = screens.onShown((side) => void told.push(side))
  const from = lit(240)
  from.width = 2_853
  from.height = 2_007
  screens.seenAs(377)
  screens.paint(from, "inside")
  const size = () => [screens.of("inside")?.width, screens.of("inside")?.height]
  expect(size()).toEqual([536, 377])
  screens.seenAs(1_131)
  expect(size()).toEqual([1_608, 1_131])
  screens.seenAs(5_000)
  expect(size()).toEqual([2_853, 2_007])
  expect(told).toEqual(["inside", "inside", "inside"])
  ends()
  screens.seenAs(500)
  expect(told).toHaveLength(3)
})
