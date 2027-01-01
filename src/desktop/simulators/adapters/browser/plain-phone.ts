import type { Side } from "../../model/fold"
import {
  faceBox,
  isPartSeen,
  partIsOf,
  parts,
  round,
  type FacePart,
} from "../../model/fold-space"
import { spotOf } from "../../model/matrix"
import type { PhoneScene, ScenePose } from "./phone-scene"

const shell = "#08080a"
const rim = "#8b8d94"

export function openPlainPhone(canvas: HTMLCanvasElement): PhoneScene | undefined {
  const pen = canvas.getContext("2d")
  if (!pen) return undefined
  const pictures = new Map<Side, HTMLCanvasElement>()
  let posed: ScenePose | undefined
  const drawFace = (part: FacePart, { space, leaf, glow }: ScenePose) => {
    const box = faceBox(space, leaf, part)
    const [wide, high] = [space.dots, space.dots * leaf.high]
    const [from, across, down] = [
      spotOf(box, 0, 0),
      spotOf(box, wide, 0),
      spotOf(box, 0, high),
    ]
    const dense = devicePixelRatio
    pen.setTransform(
      ((across.x - from.x) / wide) * dense,
      ((across.y - from.y) / wide) * dense,
      ((down.x - from.x) / high) * dense,
      ((down.y - from.y) / high) * dense,
      canvas.width / 2 + from.x * dense,
      canvas.height / 2 + from.y * dense,
    )
    const corner = round * wide
    const corners = part === "left" ? [corner, 0, 0, corner] : [0, corner, corner, 0]
    pen.beginPath()
    pen.roundRect(0, 0, wide, high, corners)
    pen.fillStyle = shell
    pen.fill()
    pen.lineWidth = 2
    pen.strokeStyle = rim
    pen.stroke()
    const side = partIsOf(part)
    const picture = pictures.get(side)
    if (!picture) return
    const edge = leaf.rim * wide
    const left = part === "right" ? 0 : edge
    const width = wide - (side === "outside" ? edge * 2 : edge)
    const half = side === "outside" ? picture.width : picture.width / 2
    pen.globalAlpha = glow[side]
    pen.drawImage(
      picture,
      part === "right" ? half : 0,
      0,
      half,
      picture.height,
      left,
      edge,
      width,
      high - edge * 2,
    )
    pen.globalAlpha = 1
  }
  const draw = () => {
    if (!posed) return
    canvas.width = Math.round(posed.width * devicePixelRatio)
    canvas.height = Math.round(posed.height * devicePixelRatio)
    for (const part of parts) if (isPartSeen(posed.degrees, part)) drawFace(part, posed)
  }
  return {
    pose: (next) => {
      posed = next
      draw()
    },
    picture: (side, picture) => {
      pictures.set(side, picture)
      draw()
    },
    close: () => canvas.remove(),
  }
}
