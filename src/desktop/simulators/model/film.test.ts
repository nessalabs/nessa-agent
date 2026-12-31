import { MAX_UPLOAD_BYTES } from "@nessa/client/internal"
import { expect, it } from "vitest"
import {
  filmBits,
  filmEnding,
  filmFrame,
  mostFilmBytes,
  mostFilmMs,
  placeInFrame,
} from "./film"

it("[SIMVIEW-022|test|whole-phone] keeps the phone whole in one frame, however it turns or opens", () => {
  const upright = { width: 1_206, height: 2_622 }
  const lying = { width: 2_622, height: 1_206 }
  const frame = filmFrame(upright, false)
  expect(frame).toEqual({ width: 588, height: 1_280 })
  expect(filmFrame({ width: 603, height: 1_071 }, false)).toEqual({
    width: 604,
    height: 1_072,
  })
  expect(placeInFrame(upright, frame)).toEqual(frame)
  const turned = placeInFrame(lying, frame)
  expect(turned.width).toBeCloseTo(588)
  expect(turned.width / turned.height).toBeCloseTo(2_622 / 1_206)
  const wide = filmFrame({ width: 1_398, height: 2_034 }, true)
  expect(wide.width).toBe(wide.height)
  expect(placeInFrame({ width: 2_853, height: 2_007 }, wide).width).toBe(wide.width)
})

it("[SIMVIEW-022|test|fits-a-message] never grows past what a message can carry", () => {
  expect((filmBits / 8) * (mostFilmMs / 1_000)).toBeLessThan(mostFilmBytes)
  expect(mostFilmBytes).toBeLessThan(MAX_UPLOAD_BYTES * 0.9)
  expect(["video/mp4", "video/webm"].map(filmEnding)).toEqual(["mp4", "webm"])
})
