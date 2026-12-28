import {
  PageErrorCode,
  type CloudLimitDetails,
  type PublishingPausedDetails,
} from "../generated/product.js"
import { fitsProductShape } from "../protocol/product-shape.js"
import { refusalCode, refusalDetails } from "./refusal-code.js"

export function cloudLimitOf(error: unknown): CloudLimitDetails | undefined {
  const details = refusalDetails(error)
  return refusalCode(error) === PageErrorCode.PageLimitReached &&
    fitsProductShape(details, "CloudLimitDetails")
    ? (details as CloudLimitDetails)
    : undefined
}

export function publishingPausedForEveryone(error: unknown): boolean | undefined {
  const details = refusalDetails(error)
  return refusalCode(error) === PageErrorCode.PublishingPaused &&
    fitsProductShape(details, "PublishingPausedDetails")
    ? (details as PublishingPausedDetails).forEveryone
    : undefined
}
