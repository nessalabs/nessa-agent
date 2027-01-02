import { extentOf, leafOf, round } from "./fold-space"
import { isLying } from "./held"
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

interface Shape {
  readonly width: number
  readonly height: number
}

function heightAt(across: number, { width, height }: Shape): number {
  const edge = (across * Math.min(width, height)) / width
  const rims = 2 * (smallRim + glassRim * edge)
  return ((across - rims) * height) / width + rims
}

function upright(phone: Phone, degrees: number, shown?: Shape): SmallSize {
  const { model } = phone
  if (model?.folds) {
    const leaf = leafOf(model)
    const across = Math.round(foldHigh / leaf.high)
    const { wide } = extentOf(degrees, leaf)
    return {
      width: across * wide,
      height: across * leaf.high,
      across,
      round: across * round,
    }
  }
  const isWide = isTablet(phone)
  const edge = isWide ? tabletWide : phoneWide
  const shape = shown ?? shapeOf(phone)
  const width =
    shape.width > shape.height
      ? heightAt(edge, { width: shape.height, height: shape.width })
      : edge
  const corner = isWide ? 0.055 : hasHomeButton(phone) ? 0.09 : 0.17
  return {
    width,
    height: heightAt(width, shape),
    across: width,
    round: edge * corner,
  }
}

export function smallSize(
  phone: Phone,
  roll: number,
  degrees: number,
  shown?: Shape,
): SmallSize {
  const size = upright(phone, degrees, shown)
  return isLying(roll) ? { ...size, width: size.height, height: size.width } : size
}
