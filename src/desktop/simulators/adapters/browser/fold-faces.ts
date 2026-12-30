import type { Side } from "../../model/fold"

export interface FoldFaces {
  outside: HTMLCanvasElement | null
  left: HTMLCanvasElement | null
  right: HTMLCanvasElement | null
}

type Part = keyof FoldFaces

export interface FacePainter {
  readonly paint: (from: HTMLCanvasElement, side: Side) => void
  readonly keep: (move: number) => void
  readonly rested: () => void
}

const partsOf: Readonly<Record<Side, readonly Part[]>> = {
  outside: ["outside"],
  inside: ["left", "right"],
}

function copy(
  from: HTMLCanvasElement,
  to: HTMLCanvasElement | null,
  left = 0,
  width = from.width,
) {
  const pen = to?.getContext("2d")
  if (!to || !pen) return
  if (to.width !== width || to.height !== from.height) {
    to.width = width
    to.height = from.height
  }
  pen.drawImage(from, left, 0, width, from.height, 0, 0, width, from.height)
}

export function facePainter(faces: FoldFaces): FacePainter {
  let lit: Side | undefined
  const kept = new Map<Side, ReadonlyMap<Part, HTMLCanvasElement>>()
  const isKept = new Set<Side>()
  let latest = 0
  let atSwitch = 0
  let isLeaving = false
  const bringBack = (side: Side) => {
    for (const [part, picture] of kept.get(side) ?? []) copy(picture, faces[part])
    isKept.delete(side)
  }
  return {
    paint: (from, side) => {
      if (lit && side !== lit) {
        bringBack(lit)
        isLeaving = latest - atSwitch > 1
        atSwitch = latest
      }
      lit = side
      if (side === "outside") return copy(from, faces.outside)
      const half = Math.ceil(from.width / 2)
      copy(from, faces.left, 0, half)
      copy(from, faces.right, from.width - half, half)
    },
    keep: (move) => {
      latest = move
      if (!lit || isLeaving || isKept.has(lit)) return
      isKept.add(lit)
      const pictures = new Map<Part, HTMLCanvasElement>()
      for (const part of partsOf[lit]) {
        const face = faces[part]
        if (!face) continue
        const picture = document.createElement("canvas")
        copy(face, picture)
        pictures.set(part, picture)
      }
      kept.set(lit, pictures)
    },
    rested: () => {
      isKept.clear()
      isLeaving = false
      atSwitch = latest
    },
  }
}
