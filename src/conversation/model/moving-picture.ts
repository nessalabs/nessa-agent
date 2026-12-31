export type Picture = {
  readonly isSeen: boolean
  readonly isCalm: boolean
  readonly canvas: "none" | "held" | "refused"
}

export type PictureEvent =
  "seen" | "left" | "calm" | "lively" | "made" | "refused" | "lost"

export const noPicture: Picture = { isSeen: false, isCalm: false, canvas: "none" }

export function pictureNext(was: Picture, event: PictureEvent): Picture {
  switch (event) {
    case "seen":
      return { ...was, isSeen: true }
    case "left":
      return { ...was, isSeen: false, canvas: "none" }
    case "calm":
      return { ...was, isCalm: true }
    case "lively":
      return { ...was, isCalm: false }
    case "made":
      return wantsCanvas(was) ? { ...was, canvas: "held" } : was
    case "refused":
      return wantsCanvas(was) ? { ...was, canvas: "refused" } : was
    case "lost":
      return was.canvas === "held" ? { ...was, canvas: "refused" } : was
  }
}

export const wantsCanvas = ({ isSeen, canvas }: Picture): boolean =>
  isSeen && canvas === "none"

export const isMoving = ({ isCalm, canvas }: Picture): boolean =>
  canvas === "held" && !isCalm
