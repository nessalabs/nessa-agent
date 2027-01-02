import type { DrawPictures, PictureSize } from "../../application/ports"
import { codecOf, type PicturePacket } from "../../model/picture-packet"
import { filmOf } from "./phone-film"
import { stillReader } from "./still-reader"

const mostWaiting = 2

function drawTurned(
  pen: CanvasRenderingContext2D,
  picture: CanvasImageSource,
  { width, height }: PictureSize,
  turn: number,
) {
  if (turn === 0) return pen.drawImage(picture, 0, 0)
  pen.save()
  pen.translate(pen.canvas.width / 2, pen.canvas.height / 2)
  pen.rotate((turn * Math.PI) / 180)
  pen.drawImage(picture, -width / 2, -height / 2)
  pen.restore()
}

function photoOf(canvas: HTMLCanvasElement, turn: number): Promise<Blob | undefined> {
  const { width, height } = canvas
  const photo = document.createElement("canvas")
  const isLying = turn % 180 !== 0
  photo.width = isLying ? height : width
  photo.height = isLying ? width : height
  const pen = photo.getContext("2d")
  if (pen) drawTurned(pen, canvas, { width, height }, turn)
  return new Promise((done) =>
    photo.toBlob((made) => done(made ?? undefined), "image/png"),
  )
}

export const drawOnCanvas: DrawPictures = (canvas, wanted) => {
  const pen = canvas.getContext("2d")
  const stills = stillReader()
  let decoder: VideoDecoder | undefined
  let isClosed = false
  let isWhole = false
  let broken: unknown
  let number = 0
  let caughtUp = () => {}

  const paint = (picture: CanvasImageSource, width: number, height: number) => {
    if (isClosed) return
    const turn = wanted.turnOf({ width, height })
    const size = turn % 180 === 0 ? { width, height } : { width: height, height: width }
    if (canvas.width !== size.width || canvas.height !== size.height) {
      canvas.width = size.width
      canvas.height = size.height
      wanted.onSize(size)
    }
    if (pen) drawTurned(pen, picture, { width, height }, turn)
    wanted.onPainted(size)
  }
  const stopVideo = () => {
    if (decoder && decoder.state !== "closed") decoder.close()
    decoder = undefined
    isWhole = false
  }
  const still = async (bytes: Uint8Array<ArrayBuffer>) => {
    stopVideo()
    const picture = await stills.read(bytes)
    if (!picture) return
    paint(picture, picture.width, picture.height)
    picture.close()
  }
  const learn = (how: Uint8Array<ArrayBuffer>) => {
    const codec = codecOf(how)
    if (!codec) throw new Error("This picture can't be read")
    stopVideo()
    decoder = new VideoDecoder({
      output: (frame) => {
        paint(frame, frame.displayWidth, frame.displayHeight)
        frame.close()
        caughtUp()
      },
      error: (cause) => {
        broken = cause
        caughtUp()
      },
    })
    decoder.ondequeue = () => caughtUp()
    decoder.configure({ codec, description: how, optimizeForLatency: true })
  }
  const decode = async (data: Uint8Array<ArrayBuffer>, type: "key" | "delta") => {
    if (type === "key") isWhole = true
    if (!decoder || !isWhole) return
    number += 1
    decoder.decode(new EncodedVideoChunk({ type, timestamp: number, data }))
    while (!isClosed && broken === undefined && decoder.decodeQueueSize > mostWaiting)
      await new Promise<void>((resolve) => (caughtUp = resolve))
  }
  const draw = async (packet: PicturePacket) => {
    if (isClosed || packet.kind === "held") return
    const { kind, bytes } = packet
    if (kind === "still") await still(bytes)
    else if (kind === "how") learn(bytes)
    else await decode(bytes, kind === "whole" ? "key" : "delta")
    if (broken !== undefined) throw broken
  }
  return {
    draw,
    photo: (turn) => photoOf(canvas, turn),
    film: (turn, folds, onFull) => filmOf(canvas, turn, folds, onFull),
    close: () => {
      isClosed = true
      caughtUp()
      stills.close()
      stopVideo()
    },
  }
}
