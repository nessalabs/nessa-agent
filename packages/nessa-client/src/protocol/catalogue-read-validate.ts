import { bounds } from "../generated/product.js"
import type {
  ConversationCatalogueHeadResult,
  ConversationCatalogueManifestResult,
  ConversationCatalogueResolveResult,
} from "../generated/product.js"
import { canonicalBase64 } from "./passive-read-validate.js"
import { fitsProductShape } from "./product-shape.js"
import type { ProductShapeName } from "../generated/product-shapes.js"

/** Representation only: sync-engine owns pass ordering and current-value semantics. */
export function checkedCatalogueShape<T>(value: unknown, name: ProductShapeName): T {
  if (!fitsProductShape(value, name))
    throw new TypeError(`Invalid catalogue transport shape: ${name}`)
  return value as T
}

export function catalogueHead(value: unknown): ConversationCatalogueHeadResult {
  return checkedCatalogueShape(value, "ConversationCatalogueHeadResult")
}
export function catalogueManifest(value: unknown): ConversationCatalogueManifestResult {
  return checkedCatalogueShape(value, "ConversationCatalogueManifestResult")
}

/** Decoded bytes and exact echoed request; callers apply engine semantic validation before commit. */
export type DecodedCatalogueResolve = Omit<
  ConversationCatalogueResolveResult,
  "payload"
> & { payload: Uint8Array }
export function catalogueResolved(value: unknown): DecodedCatalogueResolve {
  const response = checkedCatalogueShape<ConversationCatalogueResolveResult>(
    value,
    "ConversationCatalogueResolveResult",
  )
  return {
    ...response,
    payload: canonicalBase64(response.payload, bounds.maxRecordResponseBytes, true),
  }
}
