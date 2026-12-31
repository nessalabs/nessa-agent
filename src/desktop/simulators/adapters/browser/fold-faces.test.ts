// @vitest-environment jsdom
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { facePainter, type FoldFaces } from "./fold-faces"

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
  const faces: FoldFaces = { outside: lit(0), left: lit(0), right: lit(0) }
  const painter = facePainter(faces, () => now)
  const paint = (side: "outside" | "inside", ...lights: number[]) => {
    for (const light of lights) painter.paint(lit(light), side)
  }
  const seen = () =>
    [faces.outside, faces.left, faces.right].map((face) => face && shown.get(face))
  return { painter, paint, seen, faces }
}

it("[SIMVIEW-014|test|keeps-its-picture] shows no fade while the phone bends, neither of the screen that goes out nor of the one that comes on", () => {
  const { painter, paint, seen } = phone()
  paint("outside", 240)
  painter.rest(false)
  paint("outside", 230, 150, 40, 0)
  paint("inside", 0, 90, 200)
  expect(seen()).toEqual([230, 200, 200])
  paint("inside", 120, 0)
  paint("outside", 0, 100, 241)
  expect(seen()).toEqual([241, 200, 200])
})

it("[SIMVIEW-014|test|keeps-its-picture] shows a screen that really is dark after a moment, and the newest picture at rest", () => {
  const { painter, paint, seen } = phone()
  paint("outside", 240)
  painter.rest(false)
  paint("outside", 30)
  expect(seen()[0]).toBe(240)
  now = 800
  paint("outside", 30)
  expect(seen()[0]).toBe(30)
  painter.rest(true)
  paint("outside", 200)
  painter.rest(false)
  paint("outside", 20)
  expect(seen()[0]).toBe(200)
  painter.rest(true)
  expect(seen()[0]).toBe(20)
  paint("outside", 10)
  expect(seen()[0]).toBe(10)
})

it("[SIMVIEW-014|test|keeps-its-picture] shows a dark screen after a moment also when no newer picture comes", () => {
  const { painter, paint, seen } = phone()
  paint("outside", 240)
  painter.rest(false)
  paint("outside", 20)
  now = 600
  painter.look()
  expect(seen()[0]).toBe(240)
  now = 800
  painter.look()
  expect(seen()[0]).toBe(20)
  for (const light of [31, 26, 80]) {
    paint("outside", light)
    expect(seen()[0]).toBe(light)
  }
})

it("[SIMVIEW-014|test|sharp] draws each half as large as it is seen, and again when that changes", () => {
  const { painter, faces } = phone()
  let wide = 134
  vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockImplementation(() => wide)
  vi.stubGlobal("devicePixelRatio", 2)
  const from = lit(240)
  from.width = 2_853
  from.height = 2_007
  painter.paint(from, "inside")
  expect([faces.left?.width, faces.left?.height]).toEqual([268, 377])
  wide = 402
  painter.sized()
  expect([faces.right?.width, faces.right?.height]).toEqual([804, 1_131])
  wide = 2_000
  painter.sized()
  expect([faces.left?.width, faces.left?.height]).toEqual([1_427, 2_007])
  vi.unstubAllGlobals()
})
