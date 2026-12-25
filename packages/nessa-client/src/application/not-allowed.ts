import type { NotAllowedDetails } from "../generated/product.js"
import { fitsProductShape } from "../protocol/product-shape.js"
import { refusalCode, refusalDetails } from "./refusal-code.js"

export function notAllowedDetails(error: unknown): NotAllowedDetails | undefined {
  const details = refusalDetails(error)
  return refusalCode(error) === "not_allowed" &&
    fitsProductShape(details, "NotAllowedDetails")
    ? (details as NotAllowedDetails)
    : undefined
}
