import { anchorOfSpan, spanOfAnchor, type ByteSpan } from "./artifact-anchor"
import type { ArtifactAnchor, ArtifactAnchorLimits } from "./artifacts"

export interface CommentPlace {
  readonly in: "saved" | "unsaved"
  readonly anchor: ArtifactAnchor
}

export function commentPlace(
  source: string,
  saved: string,
  span: ByteSpan,
  limits: ArtifactAnchorLimits,
): CommentPlace | undefined {
  const seen = anchorOfSpan(source, span, limits)
  if (!seen) return undefined
  if (source !== saved && standsTwice(source, seen))
    return { in: "unsaved", anchor: seen }
  const there = source === saved ? span : spanOfAnchor(saved, seen)
  const anchor = there && anchorOfSpan(saved, there, limits)
  const isOnly = onlySpanOf(source, seen.quote) !== undefined
  const isKept = (side: "prefix" | "suffix") =>
    anchor?.[side] === seen[side] && (seen[side] !== "" || isOnly)
  const same = isKept("prefix") || isKept("suffix")
  return anchor && same ? { in: "saved", anchor } : { in: "unsaved", anchor: seen }
}

export function anchorNow(
  source: string,
  anchor: ArtifactAnchor,
  limits: ArtifactAnchorLimits,
): ArtifactAnchor | undefined {
  if (standsTwice(source, anchor)) return undefined
  const span = spanOfAnchor(source, anchor)
  const updated = span && anchorOfSpan(source, span, limits)
  if (!updated) return undefined
  return anchor.startRelpos !== undefined && anchor.endRelpos !== undefined
    ? { ...updated, startRelpos: anchor.startRelpos, endRelpos: anchor.endRelpos }
    : updated
}

function standsTwice(source: string, anchor: ArtifactAnchor): boolean {
  const whole = anchor.prefix + anchor.quote + anchor.suffix
  return source.indexOf(whole) !== source.lastIndexOf(whole)
}

export function onlySpanOf(source: string, quote: string): ByteSpan | undefined {
  const at = source.indexOf(quote)
  if (!quote || at < 0 || source.indexOf(quote, at + 1) >= 0) return undefined
  const start = new TextEncoder().encode(source.slice(0, at)).length
  return { start, end: start + new TextEncoder().encode(quote).length }
}
