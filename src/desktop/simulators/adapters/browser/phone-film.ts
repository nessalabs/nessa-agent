import type { Film } from "../../application/ports"
import { filmBits, filmFrame, filmTypes, placeInFrame } from "../../model/film"
import { isLying } from "../../model/held"

export function filmOf(
  from: HTMLCanvasElement,
  turn: number,
  folds: boolean,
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
  const recorder = new MediaRecorder(stream, {
    mimeType: type,
    videoBitsPerSecond: filmBits,
  })
  const parts: Blob[] = []
  recorder.ondataavailable = ({ data }) => void (data.size > 0 && parts.push(data))
  const ended = new Promise<Blob | undefined>((done) => {
    recorder.onstop = () => {
      for (const track of stream.getTracks()) track.stop()
      const [plain] = type.split(";")
      done(parts.length > 0 ? new Blob(parts, { type: plain }) : undefined)
    }
  })
  recorder.start()
  draw(turn)
  return {
    draw,
    end: () => {
      if (recorder.state !== "inactive") recorder.stop()
      return ended
    },
  }
}
