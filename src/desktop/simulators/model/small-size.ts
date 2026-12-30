import { bentAt, leafOf } from "./fold"
import { hasHomeButton, isTablet, shapeOf, type Phone } from "./phones"

const phoneWide = 136
const tabletWide = 184
const foldHigh = 196
const smallRim = 2
const glassRim = 0.03

export interface SmallSize {
  readonly width: number
  readonly height: number
  readonly across: number
  readonly round: number
}

function upright(phone: Phone, degrees: number): SmallSize {
  const { model } = phone
  if (model?.folds) {
    const { shape } = leafOf(model)
    const leaf = Math.round(foldHigh * shape)
    const width = leaf * bentAt(degrees).wide
    return { width, height: leaf / shape, across: leaf, round: leaf * 0.13 }
  }
  const isWide = isTablet(phone)
  const width = isWide ? tabletWide : phoneWide
  const shape = shapeOf(phone)
  const rims = 2 * (smallRim + glassRim * width)
  const height = ((width - rims) * shape.height) / shape.width + rims
  const corner = isWide ? 0.055 : hasHomeButton(phone) ? 0.09 : 0.17
  return { width, height, across: width, round: width * corner }
}

export function smallSize(phone: Phone, roll: number, degrees: number): SmallSize {
  const size = upright(phone, degrees)
  return Math.abs(roll) % 180 === 90
    ? { ...size, width: size.height, height: size.width }
    : size
}
