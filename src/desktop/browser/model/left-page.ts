import { noTint, stepTint, type PageTint } from "./page-tint"

export interface LeftPage {
  readonly url: string
  readonly image: string
  readonly color: string | null
}

export const leftPageMs = 10_000

export function leftPageOf(
  asked: string,
  answered: { url: string; snapshot: string | null } | null,
  tint: PageTint,
): LeftPage | null {
  if (!answered?.snapshot || answered.url !== asked) return null
  return {
    url: asked,
    image: answered.snapshot,
    color: tint.kind === "tinted" ? tint.color : null,
  }
}

export function tintOfLeft(left: LeftPage | null): PageTint {
  if (left === null) return noTint
  return stepTint(noTint, {
    kind: "read",
    url: left.url,
    color: left.color,
    cause: "clock",
  })
}
