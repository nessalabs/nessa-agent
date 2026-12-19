import type { GuideDragPicture } from "../../../host"
import type { Grab } from "./grant-guide"

const PAD = 16
const TILT = (-3 * Math.PI) / 180
const LIFT = 1.03
const RING_ALPHA = 0.14

export function dragPicture({ chip, x, y }: Grab): GuideDragPicture | null {
  const avatar = chip.querySelector("img")
  const name = chip.querySelector(".grant-name")
  if (!avatar || !name || !avatar.complete) return null
  const style = getComputedStyle(chip)
  const nameStyle = getComputedStyle(name)
  const box = chip.getBoundingClientRect()
  const spot = avatar.getBoundingClientRect()
  const word = name.getBoundingClientRect()
  const width = box.width + PAD * 2
  const height = box.height + PAD * 2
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
  paint.translate(-box.width / 2, -box.height / 2)
  paint.save()
  paint.shadowColor = "rgba(0, 0, 0, 0.4)"
  paint.shadowBlur = 14
  paint.shadowOffsetY = 6
  paint.fillStyle = style.backgroundColor
  paint.beginPath()
  paint.roundRect(0, 0, box.width, box.height, box.height / 2)
  paint.fill()
  paint.restore()
  paint.save()
  paint.beginPath()
  const radius = spot.width / 2
  const left = spot.left - box.left
  const top = spot.top - box.top
  paint.arc(left + radius, top + radius, radius, 0, Math.PI * 2)
  paint.clip()
  paint.fillStyle = "white"
  paint.fill()
  paint.drawImage(avatar, left, top, spot.width, spot.height)
  paint.restore()
  paint.save()
  paint.strokeStyle = nameStyle.color
  paint.globalAlpha = RING_ALPHA
  paint.lineWidth = 1
  paint.beginPath()
  paint.arc(left + radius, top + radius, radius + 0.5, 0, Math.PI * 2)
  paint.stroke()
  paint.restore()
  paint.fillStyle = nameStyle.color
  paint.font = `${nameStyle.fontWeight} ${nameStyle.fontSize} ${nameStyle.fontFamily}`
  paint.textBaseline = "middle"
  paint.fillText(name.textContent ?? "", word.left - box.left, box.height / 2)
  const png = canvas.toDataURL("image/png").split(",")[1]
  if (!png) return null
  return { png, width, height, grabX: x + PAD, grabY: y + PAD }
}
