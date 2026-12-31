export interface Box {
  readonly width: number
  readonly height: number
}

export const filmFrameMs = 33
export const mostFilmMs = 180_000
export const filmBits = 2_500_000
export const mostFilmBytes = 56 * 1024 * 1024
export const filmPieceMs = 1_000
const longest = 1_280
const rounding = 3

const even = (value: number) => 2 * Math.round(value / 2)

export function filmFrame({ width, height }: Box, folds: boolean): Box {
  if (folds) return { width: longest, height: longest }
  const part = Math.min(1, longest / Math.max(width, height))
  return { width: even(width * part), height: even(height * part) }
}

export function placeInFrame({ width, height }: Box, frame: Box): Box {
  const part = Math.min(frame.width / width, frame.height / height)
  const fitted = { width: width * part, height: height * part }
  const isWhole =
    frame.width - fitted.width < rounding && frame.height - fitted.height < rounding
  return isWhole ? frame : fitted
}

export const filmTypes = [
  "video/mp4;codecs=avc1.640028",
  "video/mp4",
  "video/webm;codecs=vp9",
  "video/webm",
] as const

export const filmEnding = (type: string) => (type.includes("mp4") ? "mp4" : "webm")
