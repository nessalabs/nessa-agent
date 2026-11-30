/**
 * An issue's text as the gateway takes it. The gateway is the authority on
 * both rules, and the window only applies them before it asks:
 *
 * - text is trimmed, keeps `\n` line endings, and holds no control character
 *   other than `\n` and `\t` (`bounded` in nessa-issues' values);
 * - a title and a text are bounded in UTF-8 bytes, as the product schema
 *   publishes them (`x-utf8MaxBytes`, read through the client's bounds).
 *
 * A title is made by the window, so it is cut to fit. A description or a
 * comment is what the person wrote, so it is never cut: one that is too long
 * is said, and not sent.
 */
import { titleFrom } from "../../workspace/model/transcript"

/** The byte bounds the gateway publishes for an issue's text. */
export interface IssueTextBounds {
  /** A title, in UTF-8 bytes once trimmed. */
  readonly titleBytes: number
  /** A description or a comment, in UTF-8 bytes once trimmed. */
  readonly textBytes: number
}

const encoder = new TextEncoder()

/** The UTF-8 length the gateway counts. */
export function utf8Bytes(text: string): number {
  return encoder.encode(text).length
}

/**
 * Text the gateway takes: `\r\n` and `\r` become `\n`, other control
 * characters but `\t` are dropped, and the ends are trimmed.
 */
export function gatewayText(text: string): string {
  return (
    text
      .replace(/\r\n?/g, "\n")
      // eslint-disable-next-line no-control-regex -- the gateway's own rule names these
      .replace(/[\u0000-\u0008\u000b-\u001f\u007f-\u009f]/g, "")
      .trim()
  )
}

/**
 * At most `max` UTF-8 bytes of `text`, cut between whole characters, at a
 * word where there is one, and marked with an ellipsis when cut.
 */
export function fitBytes(text: string, max: number): string {
  if (utf8Bytes(text) <= max) return text
  const ellipsis = "…"
  let room = max - utf8Bytes(ellipsis)
  let kept = ""
  for (const character of text) {
    const size = utf8Bytes(character)
    if (size > room) break
    room -= size
    kept += character
  }
  const atWord = kept.replace(/\s+\S*$/, "")
  return `${(atWord.length > 0 ? atWord : kept).trimEnd()}${ellipsis}`
}

/** How long an issue's title reads at most, in characters; the bytes may cut it shorter. */
const titleCharacters = 110

/** An issue's title: the first sentence of what it asks, short enough to read and within the gateway's bytes. */
export function issueTitle(asked: string, bounds: IssueTextBounds): string {
  return fitBytes(gatewayText(titleFrom(asked, titleCharacters)), bounds.titleBytes)
}

/** What a person wrote, as it can be sent: the text, or how far past the bound it is. */
export type IssueText =
  | { readonly kind: "empty" }
  | { readonly kind: "fits"; readonly text: string }
  | { readonly kind: "too-long"; readonly bytes: number; readonly max: number }

/** A description or a comment, checked against the gateway's bound. */
export function issueText(text: string, bounds: IssueTextBounds): IssueText {
  const sent = gatewayText(text)
  if (sent.length === 0) return { kind: "empty" }
  const bytes = utf8Bytes(sent)
  return bytes <= bounds.textBytes
    ? { kind: "fits", text: sent }
    : { kind: "too-long", bytes, max: bounds.textBytes }
}

/** Words for a text past the bound, in kilobytes as a person reads them. */
export function tooLongText(text: { bytes: number; max: number }): string {
  const kb = (bytes: number) => Math.ceil(bytes / 1024).toLocaleString()
  return `This is ${kb(text.bytes)} KB. Keep it under ${kb(text.max)} KB.`
}
