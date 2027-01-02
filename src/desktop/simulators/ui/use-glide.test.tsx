// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, expect, it, vi } from "vitest"
import { dims, folds, type Glide } from "../model/glide"
import { useGlide } from "./use-glide"

const frames: FrameRequestCallback[] = []
const host = document.createElement("div")
const root = createRoot(host)

function Shown({ to, glide }: { to: number; glide: Glide }) {
  return String(useGlide(to, glide))
}

const show = (to: number, glide: Glide) =>
  act(async () => root.render(<Shown to={to} glide={glide} />))
const frameAt = (ms: number) =>
  act(async () => frames.splice(0).forEach((each) => each(ms)))

vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
vi.stubGlobal("requestAnimationFrame", (each: FrameRequestCallback) => frames.push(each))
vi.stubGlobal("cancelAnimationFrame", () => frames.splice(0))
afterEach(() => {
  frames.splice(0)
  delete document.documentElement.dataset.motion
})

it("[SIMVIEW-014|test|glides] ends where it was going when the window was too busy to draw the way there", async () => {
  await show(0, folds)
  await show(180, folds)
  await frameAt(0)
  await frameAt(5_000)
  expect(host.textContent).toBe("180")
  await show(0, folds)
  await frameAt(6_000)
  await frameAt(6_100)
  expect(Number(host.textContent)).toBeGreaterThan(0)
  await frameAt(9_000)
  expect(host.textContent).toBe("0")
})

it("[SIMVIEW-014|test|glides] fades a screen out, and does not switch it", async () => {
  await show(1, dims)
  await frameAt(0)
  await frameAt(5_000)
  await show(0, dims)
  await frameAt(10_000)
  await frameAt(10_060)
  const half = Number(host.textContent)
  expect(half).toBeGreaterThan(0)
  expect(half).toBeLessThan(1)
})

it("[SIMVIEW-014|test|glides] is there at once when less motion is asked for on the way", async () => {
  await show(0, folds)
  await frameAt(0)
  await frameAt(20_000)
  await show(180, folds)
  await frameAt(30_000)
  await frameAt(30_050)
  expect(host.textContent).not.toBe("180")
  document.documentElement.dataset.motion = "reduced"
  await frameAt(30_060)
  expect(host.textContent).toBe("180")
  expect(frames).toHaveLength(0)
})
