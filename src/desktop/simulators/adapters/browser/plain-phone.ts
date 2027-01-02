import type { Side } from "../../model/fold"
import {
  faceBox,
  innerRound,
  isPartSeen,
  partIsOf,
  parts,
  round,
  type FacePart,
} from "../../model/fold-space"
import { spotOf, type Spot } from "../../model/matrix"
import type { PhoneScene, ScenePose } from "./phone-scene"

const shell = "#08080a"
const rim = "#8b8d94"
const strips = 24
const cornerSteps = 10

function outline(
  [left, top, right, bottom]: readonly [number, number, number, number],
  [before, after]: readonly [number, number],
): Spot[] {
  return [
    { x: right - after, y: top + after, size: after, from: -90 },
    { x: right - after, y: bottom - after, size: after, from: 0 },
    { x: left + before, y: bottom - before, size: before, from: 90 },
    { x: left + before, y: top + before, size: before, from: 180 },
  ].flatMap(({ x, y, size, from }) =>
    Array.from({ length: cornerSteps + 1 }, (_, step) => {
      const angle = ((from + (step / cornerSteps) * 90) / 180) * Math.PI
      return { x: x + Math.cos(angle) * size, y: y + Math.sin(angle) * size }
    }),
  )
}

export function openPlainPhone(canvas: HTMLCanvasElement): PhoneScene | undefined {
  const pen = canvas.getContext("2d")
  if (!pen) return undefined
  const pictures = new Map<Side, HTMLCanvasElement>()
  let posed: ScenePose | undefined
  const drawFace = (part: FacePart, { space, leaf, glow }: ScenePose) => {
    const box = faceBox(space, leaf, part)
    const [wide, high] = [space.dots, space.dots * leaf.high]
    const dense = devicePixelRatio
    const [middle, centre] = [canvas.width / 2, canvas.height / 2]
    const trace = (spots: readonly Spot[]) => {
      pen.setTransform(dense, 0, 0, dense, middle, centre)
      pen.beginPath()
      for (const { x, y } of spots) {
        const spot = spotOf(box, x, y)
        pen.lineTo(spot.x, spot.y)
      }
      pen.closePath()
    }
    const corner = round * wide
    trace(outline([0, 0, wide, high], part === "left" ? [corner, 0] : [0, corner]))
    pen.fillStyle = shell
    pen.fill()
    pen.lineWidth = 2
    pen.strokeStyle = rim
    pen.stroke()
    const side = partIsOf(part)
    const picture = pictures.get(side)
    if (!picture) return
    const edge = leaf.rim * wide
    const [left, right] = [
      part === "right" ? 0 : edge,
      part === "left" ? wide : wide - edge,
    ]
    const [tight, loose] = [innerRound * wide, corner - edge]
    const corners = {
      right: [0, loose],
      left: [loose, 0],
      outside: [tight, loose],
    } as const
    pen.save()
    trace(outline([left, edge, right, high - edge], corners[part]))
    pen.clip()
    const half = side === "outside" ? picture.width : picture.width / 2
    const [taken, strip] = [half / strips, (right - left) / strips]
    for (let each = 0; each < strips; each += 1) {
      const begins = left + each * strip
      const [from, across, down] = [
        spotOf(box, begins, 0),
        spotOf(box, begins + strip, 0),
        spotOf(box, begins, high),
      ]
      pen.setTransform(
        ((across.x - from.x) / strip) * dense,
        ((across.y - from.y) / strip) * dense,
        ((down.x - from.x) / high) * dense,
        ((down.y - from.y) / high) * dense,
        middle + from.x * dense,
        centre + from.y * dense,
      )
      const more = each === strips - 1 ? 1 : 2
      pen.drawImage(
        picture,
        (part === "right" ? half : 0) + each * taken,
        0,
        taken * more,
        picture.height,
        0,
        edge - 2,
        strip * more,
        high - edge * 2 + 4,
      )
    }
    trace(outline([left, edge, right, high - edge], [0, 0]))
    pen.globalAlpha = 1 - glow[side]
    pen.fill()
    pen.restore()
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
