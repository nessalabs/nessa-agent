// @vitest-environment jsdom
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { facePainter, type FoldFaces } from "./fold-faces"

const shown = new WeakMap<HTMLCanvasElement, string>()
const canvas = (picture = "", width = 10) => {
  const made = document.createElement("canvas")
  made.width = width
  made.height = 10
  shown.set(made, picture)
  return made
}

beforeEach(() => {
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockImplementation(function (
    this: HTMLCanvasElement,
  ) {
    return {
      drawImage: (from: HTMLCanvasElement) => shown.set(this, shown.get(from) ?? ""),
    } as never
  })
})
afterEach(() => vi.restoreAllMocks())

it("[SIMVIEW-014|test|keeps-its-picture] a screen that goes out keeps the picture it had before the phone moved, not the one iOS faded", () => {
  const faces: FoldFaces = { outside: canvas(), left: canvas(), right: canvas() }
  const seen = () =>
    [faces.outside, faces.left, faces.right].map((face) => face && shown.get(face))
  const painter = facePainter(faces)
  painter.keep()
  painter.paint(canvas("home"), "outside")
  painter.keep()
  painter.paint(canvas("faded"), "outside")
  painter.keep()
  expect(seen()).toEqual(["faded", "", ""])
  painter.paint(canvas("desk"), "inside")
  expect(seen()).toEqual(["home", "desk", "desk"])
  painter.keep()
  painter.paint(canvas("faded"), "inside")
  painter.paint(canvas("lock"), "outside")
  expect(seen()).toEqual(["lock", "desk", "desk"])
  painter.keep()
  painter.rested()
  painter.paint(canvas("news"), "outside")
  painter.keep()
  painter.paint(canvas("faded"), "outside")
  painter.paint(canvas("maps"), "inside")
  expect(seen()).toEqual(["news", "maps", "maps"])
  painter.paint(canvas("faded"), "inside")
  painter.paint(canvas("news"), "outside")
  expect(seen()).toEqual(["news", "desk", "desk"])
})
