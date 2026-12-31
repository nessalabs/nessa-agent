import type { Film } from "../../application/ports"
import {
  filmBits,
  filmFrame,
  filmPieceMs,
  filmTypes,
  mostFilmBytes,
  placeInFrame,
} from "../../model/film"
import { isLying } from "../../model/held"

function started(stream: MediaStream, mimeType: string): MediaRecorder | undefined {
  try {
    const recorder = new MediaRecorder(stream, {
      mimeType,
      videoBitsPerSecond: filmBits,
    })
    recorder.start(filmPieceMs)
    return recorder
  } catch {
    return undefined
  }
}

export function filmOf(
  from: HTMLCanvasElement,
  turn: number,
  folds: boolean,
  onFull: () => void,
): Film | undefined {
  if (typeof MediaRecorder === "undefined") return undefined
  const type = filmTypes.find((each) => MediaRecorder.isTypeSupported(each))
  const canvas = document.createElement("canvas")
  const pen = canvas.getContext("2d", { alpha: false })
  if (!type || !pen || !canvas.captureStream || from.width === 0) return undefined
  const seen = (roll: number) =>
    isLying(roll)
      ? { width: from.height, height: from.width }
      : { width: from.width, height: from.height }
  const frame = filmFrame(seen(turn), folds)
  canvas.width = frame.width
  canvas.height = frame.height
  pen.imageSmoothingQuality = "high"
  const draw = (roll: number) => {
    const place = placeInFrame(seen(roll), frame)
    const [across, down] = isLying(roll)
      ? [place.height, place.width]
      : [place.width, place.height]
    pen.fillRect(0, 0, frame.width, frame.height)
    pen.save()
    pen.translate(frame.width / 2, frame.height / 2)
    pen.rotate((roll * Math.PI) / 180)
    pen.drawImage(from, -across / 2, -down / 2, across, down)
    pen.restore()
  }
  const stream = canvas.captureStream()
  const stop = () => {
    for (const track of stream.getTracks()) track.stop()
  }
  const recorder = started(stream, type)
  if (!recorder) {
    stop()
    return undefined
  }
  const parts: Blob[] = []
  let bytes = 0
  recorder.ondataavailable = ({ data }) => {
    if (data.size === 0) return
    parts.push(data)
    const isFull = bytes < mostFilmBytes && bytes + data.size >= mostFilmBytes
    bytes += data.size
    if (isFull && recorder.state !== "inactive") onFull()
  }
  const ended = new Promise<Blob | undefined>((done) => {
    recorder.onstop = () => {
      stop()
      const [plain] = type.split(";")
      done(parts.length > 0 ? new Blob(parts, { type: plain }) : undefined)
    }
  })
  draw(turn)
  return {
    draw,
    end: () => {
      if (recorder.state !== "inactive") recorder.stop()
      return ended
    },
  }
}
