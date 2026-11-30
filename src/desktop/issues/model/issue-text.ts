import { titleFrom } from "../../workspace/model/transcript"

export interface IssueTextBounds {
  readonly titleBytes: number
  readonly textBytes: number
}

const encoder = new TextEncoder()

export function utf8Bytes(text: string): number {
  return encoder.encode(text).length
}

function kept(character: string): boolean {
  const code = character.codePointAt(0) ?? 0
  if (code === 0x09 || code === 0x0a) return true
  return code > 0x1f && (code < 0x7f || code > 0x9f)
}

export function gatewayText(text: string): string {
  return Array.from(text.replace(/\r\n?/g, "\n")).filter(kept).join("").trim()
}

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

const titleCharacters = 110

export function issueTitle(asked: string, bounds: IssueTextBounds): string {
  return fitBytes(gatewayText(titleFrom(asked, titleCharacters)), bounds.titleBytes)
}

export type IssueText =
  | { readonly kind: "empty" }
  | { readonly kind: "fits"; readonly text: string }
  | { readonly kind: "too-long"; readonly bytes: number; readonly max: number }

export function issueText(text: string, bounds: IssueTextBounds): IssueText {
  const sent = gatewayText(text)
  if (sent.length === 0) return { kind: "empty" }
  const bytes = utf8Bytes(sent)
  return bytes <= bounds.textBytes
    ? { kind: "fits", text: sent }
    : { kind: "too-long", bytes, max: bounds.textBytes }
}

export function tooLongText(text: { bytes: number; max: number }): string {
  const kb = (bytes: number) => Math.ceil(bytes / 1024).toLocaleString()
  return `This is ${kb(text.bytes)} KB. Keep it under ${kb(text.max)} KB.`
}
