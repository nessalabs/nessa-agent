import {
  isMoving,
  noPicture,
  pictureNext,
  wantsCanvas,
  type PictureEvent,
} from "../model/moving-picture"

export type Aim = readonly [number, number]

export type Canvas = {
  readonly draw: (seconds: number, at: Aim) => void
  readonly free: () => void
}

export type PictureNeeds = {
  readonly open: (lost: () => void) => Canvas | undefined
  readonly nextFrame: (draw: (nowMs: number) => void) => () => void
}

export type RunningPicture = {
  readonly tell: (
    event: Extract<PictureEvent, "seen" | "left" | "calm" | "lively">,
  ) => void
  readonly aim: (at: Aim) => void
  readonly resized: () => void
}

export const FRAME_MS = 1_000 / 24
const FRAME_LEEWAY_MS = 4
const LONGEST_STEP_MS = 100
const SETTLES_PER_SECOND = 3.4
const FIRST_SECOND = 20

export function runPicture(
  { open, nextFrame }: PictureNeeds,
  first: Aim,
): RunningPicture {
  let picture = noPicture
  let canvas: Canvas | undefined
  let stop: (() => void) | undefined
  let lastMs: number | undefined
  let seconds = FIRST_SECOND
  let goal = first
  let at = first

  const still = () => {
    at = goal
    canvas?.draw(seconds, at)
  }
  const frame = (nowMs: number) => {
    stop = nextFrame(frame)
    const passed = nowMs - (lastMs ?? nowMs - FRAME_MS)
    if (passed < FRAME_MS - FRAME_LEEWAY_MS) return
    lastMs = nowMs
    const step = Math.min(passed, LONGEST_STEP_MS) / 1_000
    seconds += step
    const share = 1 - Math.exp(-step * SETTLES_PER_SECOND)
    at = [at[0] + (goal[0] - at[0]) * share, at[1] + (goal[1] - at[1]) * share]
    canvas?.draw(seconds, at)
  }
  const go = (event: PictureEvent) => {
    picture = pictureNext(picture, event)
    if (picture.canvas !== "held" && canvas) {
      canvas.free()
      canvas = undefined
    }
    if (!isMoving(picture)) {
      stop?.()
      stop = undefined
      lastMs = undefined
    }
    if (wantsCanvas(picture)) {
      canvas = open(() => go("lost"))
      return go(canvas ? "made" : "refused")
    }
    if (picture.canvas !== "held") return
    if (isMoving(picture)) stop ??= nextFrame(frame)
    else still()
  }
  const drawAgain = () => {
    if (picture.canvas === "held" && !isMoving(picture)) still()
  }
  return {
    tell: go,
    aim: (next) => {
      goal = next
      drawAgain()
    },
    resized: drawAgain,
  }
}
