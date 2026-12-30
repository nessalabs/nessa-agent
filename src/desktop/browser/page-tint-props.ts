import type { CSSProperties } from "react"
import type { Ink } from "../../contrast"
import { quietInk, type PageTint } from "./model/page-tint"

export function pageTintProps(tint: PageTint): {
  "data-page-ink"?: Ink
  "data-page-quiet"?: "dimmed" | "full"
  style?: CSSProperties
} {
  if (tint.kind === "none") return {}
  return {
    "data-page-ink": tint.ink,
    "data-page-quiet": quietInk(tint.color, tint.ink),
    style: { backgroundColor: tint.color },
  }
}
