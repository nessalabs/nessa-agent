import type {
  FileAttachment,
  ImageReference,
  ImageReferencePart,
  LinkedFile,
  LinkedFileReferencePart,
  UploadedFileReference,
  UploadedFileReferencePart,
} from "./attachments"
import {
  opensLikeQuote,
  quotedMessageOf,
  quotedMessageText,
  type QuotedPassage,
  type QuotedSelection,
} from "./quoted-selections"

export type QuotePart = { type: "quote" } & QuotedSelection

export type MessagePart =
  | { type: "text"; text: string }
  | { type: "pasted-text"; id: string; text: string }
  | QuotePart
  | FileAttachment
  | ImageReferencePart
  | LinkedFileReferencePart
  | UploadedFileReferencePart

export type MessageContent = MessagePart[]

export function contentText(content: MessageContent): string {
  return content
    .map((part) => (part.type === "text" || part.type === "pasted-text" ? part.text : ""))
    .join("")
}

export function contentQuotes(content: MessageContent): QuotePart[] {
  return content.filter((part) => part.type === "quote")
}

export function contentMessage(content: MessageContent): string {
  const text = contentText(content)
  const quotes = contentQuotes(content)
  return quotes.length > 0 || opensLikeQuote(text)
    ? quotedMessageText(quotes, text)
    : text
}

export function quoteContent(passages: readonly QuotedPassage[]): MessageContent {
  return passages.map((passage, index) => ({
    type: "quote",
    id: `q${index}`,
    ...passage,
  }))
}

export function writtenContent(message: string): MessageContent {
  const read = quotedMessageOf(message)
  if (!read) return textContent(message)
  return [...quoteContent(read.passages), ...textContent(read.text)]
}

export function textContent(text: string): MessageContent {
  return text ? [{ type: "text", text }] : []
}

export function referencedContent(
  text: string,
  images: readonly ImageReference[],
  files: readonly LinkedFile[] = [],
  uploads: readonly UploadedFileReference[] = [],
): MessageContent {
  return [
    ...writtenContent(text),
    ...images.map((image) => ({
      type: "image-reference" as const,
      digest: image.digest,
      mediaType: image.mediaType,
      size: image.size,
    })),
    ...files.map((file) => ({ type: "file-reference" as const, path: file.path })),
    ...uploads.map((file) => ({ type: "uploaded-file-reference" as const, ...file })),
  ]
}
