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
  painter.keep(0)
  painter.paint(canvas("home"), "outside")
  painter.keep(1)
  painter.paint(canvas("faded"), "outside")
  painter.keep(1)
  expect(seen()).toEqual(["faded", "", ""])
  painter.paint(canvas("desk"), "inside")
  expect(seen()).toEqual(["home", "desk", "desk"])
  painter.keep(2)
  painter.paint(canvas("faded"), "inside")
  painter.paint(canvas("lock"), "outside")
  expect(seen()).toEqual(["lock", "desk", "desk"])
  painter.keep(3)
  painter.rested()
  painter.paint(canvas("news"), "outside")
  painter.keep(4)
  painter.paint(canvas("faded"), "outside")
  painter.paint(canvas("maps"), "inside")
  expect(seen()).toEqual(["news", "maps", "maps"])
  painter.paint(canvas("faded"), "inside")
  painter.paint(canvas("news"), "outside")
  expect(seen()).toEqual(["news", "desk", "desk"])
})

it("[SIMVIEW-014|test|keeps-its-picture] a screen lit while a newer press is already leaving it is not kept as it fades", () => {
  const faces: FoldFaces = { outside: canvas(), left: canvas(), right: canvas() }
  const painter = facePainter(faces)
  const lights = (picture: string, side: "outside" | "inside") =>
    painter.paint(canvas(picture), side)
  lights("home", "outside")
  painter.keep(1)
  lights("desk", "inside")
  painter.keep(2)
  lights("home", "outside")
  painter.rested()
  painter.keep(3)
  painter.keep(4)
  lights("faded", "inside")
  painter.keep(5)
  lights("home", "outside")
  expect(faces.left && shown.get(faces.left)).toBe("desk")
})
