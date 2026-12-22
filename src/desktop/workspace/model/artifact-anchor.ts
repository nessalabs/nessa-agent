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

const contextNeeded = 12
const quoteEnough = 24

function contextKept(
  text: string,
  { quote, prefix, suffix }: ArtifactAnchor,
  at: number,
) {
  const after = at + quote.length
  let before = 0
  while (before < prefix.length && prefix.at(-1 - before) === text[at - 1 - before])
    before += 1
  let behind = 0
  while (behind < suffix.length && suffix[behind] === text[after + behind]) behind += 1
  const atStart = before === prefix.length && at === before
  const atEnd = behind === suffix.length && after + behind === text.length
  return {
    kept: before + behind,
    known: before >= contextNeeded || behind >= contextNeeded || atStart || atEnd,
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
  const [best, second] = found
    .map((at) => ({ at, ...contextKept(text, anchor, at) }))
    .sort((one, other) => other.kept - one.kept)
  if (best === undefined) return undefined
  const alike = anchor.prefix.length + anchor.suffix.length
  if (best.kept === second?.kept && best.kept < alike) return undefined
  if (!best.known && (second || anchor.quote.length < quoteEnough)) return undefined
  const { at } = best
  const start = bytes(text.slice(0, at)).length
  return { start, end: start + bytes(anchor.quote).length }
}
