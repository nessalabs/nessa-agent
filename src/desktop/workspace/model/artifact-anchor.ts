import type { ArtifactAnchor, ArtifactAnchorLimits } from "./artifacts"

export interface ByteSpan {
  readonly start: number
  readonly end: number
}

const encoder = new TextEncoder()
const decoder = new TextDecoder()

function bytes(text: string) {
  return encoder.encode(text)
}

export function anchorOfSpan(
  text: string,
  span: ByteSpan,
  { quoteBytes, anchorContextCharacters: context }: ArtifactAnchorLimits,
): ArtifactAnchor | undefined {
  const all = bytes(text)
  if (span.start < 0 || span.end > all.length || span.start >= span.end) return undefined
  const quote = decoder.decode(all.subarray(span.start, span.end))
  if (!quote.trim() || bytes(quote).length > quoteBytes) return undefined
  const before = [...decoder.decode(all.subarray(0, span.start))]
  const after = [...decoder.decode(all.subarray(span.end))]
  return {
    quote,
    prefix: before.slice(-context).join(""),
    suffix: after.slice(0, context).join(""),
  }
}

export function spanOfAnchor(text: string, anchor: ArtifactAnchor): ByteSpan | undefined {
  const found: number[] = []
  for (
    let at = text.indexOf(anchor.quote);
    at >= 0 && anchor.quote;
    at = text.indexOf(anchor.quote, at + 1)
  )
    found.push(at)
  if (found.length === 0) return undefined
  const fits = (at: number) =>
    text.slice(0, at).endsWith(anchor.prefix) &&
    text.slice(at + anchor.quote.length).startsWith(anchor.suffix)
  const at = found.find(fits) ?? found[0] ?? 0
  const start = bytes(text.slice(0, at)).length
  return { start, end: start + bytes(anchor.quote).length }
}
