import type { Side } from "../../model/fold"

export interface FoldFaces {
  outside: HTMLCanvasElement | null
  left: HTMLCanvasElement | null
  right: HTMLCanvasElement | null
}

function copy(
  from: HTMLCanvasElement,
  to: HTMLCanvasElement | null,
  left: number,
  width: number,
) {
  const pen = to?.getContext("2d")
  if (!to || !pen) return
  if (to.width !== width || to.height !== from.height) {
    to.width = width
    to.height = from.height
  }
  pen.drawImage(from, left, 0, width, from.height, 0, 0, width, from.height)
}

export function paintFaces(from: HTMLCanvasElement, faces: FoldFaces, side: Side) {
  if (side === "outside") return copy(from, faces.outside, 0, from.width)
  const half = Math.ceil(from.width / 2)
  copy(from, faces.left, 0, half)
  copy(from, faces.right, from.width - half, half)
}
