import type {
  ConversationPermission,
  ConversationQuestion,
} from "../generated/product.js"
import { bounds, ProductMethod } from "../generated/product.js"
import type { ProductShapeName } from "../generated/product-shapes.js"
import {
  conversationPermission,
  conversationQuestion,
  permissionReviewRange,
  reviewKeyPattern,
} from "../protocol/conversation-validate.js"
import { checkedShape } from "../protocol/product-shape.js"

export type ReadRange = (range: {
  readonly offset: number
  readonly maxBytes: number
}) => Promise<unknown>

export function validShownKey(key: string): string {
  if (!reviewKeyPattern.test(key)) throw new TypeError("Use a key from a view")
  return key
}

async function whole(
  method: string,
  shape: ProductShapeName,
  readRange: ReadRange,
): Promise<unknown> {
  const maxBytes = bounds.maxReviewRangeBytes
  const parts: Uint8Array[] = []
  let offset = 0
  let totalBytes: number | undefined
  do {
    const range = permissionReviewRange(
      await readRange({ offset, maxBytes }),
      offset,
      maxBytes,
      totalBytes,
    )
    totalBytes = range.totalBytes
    parts.push(range.bytes)
    offset += range.bytes.byteLength
  } while (offset < totalBytes)
  const bytes = new Uint8Array(offset)
  let at = 0
  for (const part of parts) {
    bytes.set(part, at)
    at += part.byteLength
  }
  return checkedShape(
    method,
    JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(bytes)),
    shape,
  )
}

export async function shownReview(
  review: string,
  readRange: ReadRange,
): Promise<ConversationPermission> {
  const method = ProductMethod.ConversationPermissionReview
  const shown = conversationPermission(
    await whole(method, "ConversationPermission", readRange),
  )
  if (shown.review !== review) throw new Error("Review response is another review")
  return shown
}

export async function shownQuestion(
  question: string,
  readRange: ReadRange,
): Promise<ConversationQuestion> {
  const method = ProductMethod.ConversationQuestionReview
  const shown = conversationQuestion(
    await whole(method, "ConversationQuestion", readRange),
  )
  if (shown.question !== question)
    throw new Error("Question response is another question")
  return shown
}
