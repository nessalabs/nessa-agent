// @vitest-environment jsdom
import { afterEach, expect, it, vi } from "vitest"
import { holdStill, slideAnimation, startOnceDrawn } from "./hold-still"

afterEach(() => vi.unstubAllGlobals())

it("starts what is held still inside a waiting slide with that slide", () => {
  const frames: FrameRequestCallback[] = []
  vi.stubGlobal("requestAnimationFrame", (callback: FrameRequestCallback) =>
    frames.push(callback),
  )
  class Effect {
    getKeyframes = () => [{ transform: "translateX(240px)" }]
    getTiming = () => ({ duration: 340, easing: "linear" })
  }
  vi.stubGlobal("KeyframeEffect", Effect)
  const slide = {
    id: slideAnimation,
    effect: new Effect(),
    currentTime: 0,
    playbackRate: 1,
  } as unknown as Animation
  const counter = { currentTime: 0, playbackRate: 1 } as unknown as Animation
  const column = document.createElement("div")
  const title = document.createElement("h2")
  column.append(title)
  Object.assign(column, { getAnimations: () => [slide] })
  Object.assign(title, { animate: () => counter })

  startOnceDrawn([slide])
  expect(holdStill(title)).toEqual([counter])
  expect([slide.playbackRate, counter.playbackRate]).toEqual([0, 0])

  frames.splice(0).forEach((run) => run(16))
  expect([slide.playbackRate, counter.playbackRate]).toEqual([0, 0])
  frames.splice(0).forEach((run) => run(32))
  expect([slide.playbackRate, counter.playbackRate]).toEqual([1, 1])
})
