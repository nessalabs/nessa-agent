import type { GuideDragPicture } from "../../../host"

const PAD = 16
const TILT = (-3 * Math.PI) / 180
const LIFT = 1.03
const RING_ALPHA = 0.1
const SHADOW_BLUR = 14
const SHADOW_DROP = 6

export interface Grab {
  readonly x: number
  readonly y: number
}

export interface PillPicture {
  readonly png: string
  readonly width: number
  readonly height: number
}

export function dragPicture(
  { x, y }: Grab,
  { png, width, height }: PillPicture,
): GuideDragPicture {
  const held = heldAt(x - (width / 2 - PAD), y - (height / 2 - PAD))
  return { png, width, height, grabX: held.x + width / 2, grabY: held.y + height / 2 }
}

export function pillPicture(chip: HTMLElement): PillPicture | null {
  try {
    return paintPill(chip)
  } catch (error: unknown) {
    console.warn("The Nessa pill could not be drawn for the drag", error)
    return null
  }
}

function paintPill(chip: HTMLElement): PillPicture | null {
  const avatar = chip.querySelector("img")
  const name = chip.querySelector<HTMLElement>(".grant-name")
  const disc = avatar?.parentElement
  if (!avatar || !name || !disc || avatar.naturalWidth === 0) {
    console.warn("The Nessa pill is not ready to be drawn for the drag")
    return null
  }
  const style = getComputedStyle(chip)
  const nameStyle = getComputedStyle(name)
  const pill = { width: chip.offsetWidth, height: chip.offsetHeight }
  const spot = { left: disc.offsetLeft, top: disc.offsetTop, size: disc.offsetWidth }
  const width = pill.width + PAD * 2
  const height = pill.height + PAD * 2
  const scale = Math.max(2, window.devicePixelRatio)
  const canvas = document.createElement("canvas")
  canvas.width = Math.round(width * scale)
  canvas.height = Math.round(height * scale)
  const paint = canvas.getContext("2d")
  if (!paint) return null
  paint.scale(scale, scale)
  paint.translate(width / 2, height / 2)
  paint.rotate(TILT)
  paint.scale(LIFT, LIFT)
  paint.translate(-pill.width / 2, -pill.height / 2)
  paint.save()
  paint.shadowColor = "rgba(0, 0, 0, 0.4)"
  paint.shadowBlur = SHADOW_BLUR * scale
  paint.shadowOffsetY = SHADOW_DROP * scale
  paint.fillStyle = style.backgroundColor
  paint.beginPath()
  paint.roundRect(0, 0, pill.width, pill.height, pill.height / 2)
  paint.fill()
  paint.restore()
  const radius = spot.size / 2
  const centreX = spot.left + radius
  const centreY = spot.top + radius
  paint.save()
  paint.beginPath()
  paint.arc(centreX, centreY, radius, 0, Math.PI * 2)
  paint.clip()
  paint.drawImage(avatar, spot.left, spot.top, spot.size, spot.size)
  paint.restore()
  paint.save()
  paint.strokeStyle = nameStyle.color
  paint.globalAlpha = RING_ALPHA
  paint.lineWidth = 1
  paint.beginPath()
  paint.arc(centreX, centreY, radius + 0.5, 0, Math.PI * 2)
  paint.stroke()
  paint.restore()
  paint.fillStyle = nameStyle.color
  paint.font = `${nameStyle.fontWeight} ${nameStyle.fontSize} ${nameStyle.fontFamily}`
  paint.textBaseline = "middle"
  paint.fillText(name.textContent ?? "", name.offsetLeft, pill.height / 2)
  const png = canvas.toDataURL("image/png").split(",")[1]
  return png ? { png, width, height } : null
}

function heldAt(x: number, y: number): { x: number; y: number } {
  const cos = Math.cos(TILT)
  const sin = Math.sin(TILT)
  return {
    x: LIFT * (x * cos - y * sin),
    y: LIFT * (x * sin + y * cos),
  }
}
