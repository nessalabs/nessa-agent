import type { CSSProperties } from "react"
import type { PageInk, PageTint } from "./model/page-tint"

export function pageTintProps(tint: PageTint): {
  "data-page-ink"?: PageInk
  style?: CSSProperties
} {
  if (tint.kind === "none") return {}
  return { "data-page-ink": tint.ink, style: { backgroundColor: tint.color } }
}
