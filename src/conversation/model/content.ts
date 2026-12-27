import type {
  FileAttachment,
  ImageReference,
  ImageReferencePart,
  LinkedFile,
  LinkedFileReferencePart,
  UploadedFileReference,
  UploadedFileReferencePart,
} from "./attachments"

export type MessagePart =
  | { type: "text"; text: string }
  | { type: "pasted-text"; id: string; text: string }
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
    ...textContent(text),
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
