import { anchorOfSpan, spanOfAnchor, type ByteSpan } from "./artifact-anchor"
import type { ArtifactAnchor, ArtifactAnchorLimits } from "./artifacts"

export type CommentPlace =
  | { readonly in: "saved"; readonly anchor: ArtifactAnchor }
  | { readonly in: "unsaved"; readonly anchor: ArtifactAnchor }

export function commentPlace(
  source: string,
  saved: string,
  span: ByteSpan,
  limits: ArtifactAnchorLimits,
): CommentPlace | undefined {
  const seen = anchorOfSpan(source, span, limits)
  if (!seen) return undefined
  const there = source === saved ? span : spanOfAnchor(saved, seen)
  const anchor = there && anchorOfSpan(saved, there, limits)
  const same = anchor?.prefix === seen.prefix || anchor?.suffix === seen.suffix
  return anchor && same ? { in: "saved", anchor } : { in: "unsaved", anchor: seen }
}

export function anchorNow(
  source: string,
  anchor: ArtifactAnchor,
  limits: ArtifactAnchorLimits,
): ArtifactAnchor | undefined {
  const span = spanOfAnchor(source, anchor)
  return span && anchorOfSpan(source, span, limits)
}

export function onlySpanOf(source: string, quote: string): ByteSpan | undefined {
  const at = source.indexOf(quote)
  if (!quote || at < 0 || source.indexOf(quote, at + 1) >= 0) return undefined
  const start = new TextEncoder().encode(source.slice(0, at)).length
  return { start, end: start + new TextEncoder().encode(quote).length }
}
