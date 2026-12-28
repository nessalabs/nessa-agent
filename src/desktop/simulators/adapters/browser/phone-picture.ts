import type { DrawPictures } from "../../application/ports"
import { codecOf, type PicturePacket } from "../../model/picture-packet"

const mostWaiting = 2

export const drawOnCanvas: DrawPictures = (canvas, onSize) => {
  const pen = canvas.getContext("2d")
  let decoder: VideoDecoder | undefined
  let isClosed = false
  let isWhole = false
  let broken: unknown
  let number = 0
  let caughtUp = () => {}

  const paint = (picture: CanvasImageSource, width: number, height: number) => {
    if (isClosed) return
    if (canvas.width !== width || canvas.height !== height) {
      canvas.width = width
      canvas.height = height
      onSize({ width, height })
    }
    pen?.drawImage(picture, 0, 0)
  }
  const still = async (bytes: Uint8Array<ArrayBuffer>) => {
    const picture = await createImageBitmap(new Blob([bytes], { type: "image/jpeg" }))
    if (!isWhole) paint(picture, picture.width, picture.height)
    picture.close()
  }
  const learn = (how: Uint8Array<ArrayBuffer>) => {
    const codec = codecOf(how)
    if (!codec) throw new Error("This picture can't be read")
    if (decoder && decoder.state !== "closed") decoder.close()
    isWhole = false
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
  const draw = async ({ kind, bytes }: PicturePacket) => {
    if (isClosed) return
    if (kind === "still") await still(bytes)
    else if (kind === "how") learn(bytes)
    else await decode(bytes, kind === "whole" ? "key" : "delta")
    if (broken !== undefined) throw broken
  }
  return {
    draw,
    close: () => {
      isClosed = true
      caughtUp()
      if (decoder && decoder.state !== "closed") decoder.close()
    },
  }
}
