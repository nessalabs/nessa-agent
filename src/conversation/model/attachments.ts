import type { MessageContent, MessagePart } from "./content"
import type { HeldFile } from "./held-files"

export type UploadFailure =
  | "unreadable"
  | "unsupported-image"
  | "too-large"
  | "image-input-unsupported"
  | "conversation-deleted"
  | "busy"
  | "interrupted"
  | "unavailable"
  | "rejected"

export const STORED_IMAGE_TYPES = [
  "image/png",
  "image/jpeg",
  "image/gif",
  "image/webp",
] as const
export type StoredImageType = (typeof STORED_IMAGE_TYPES)[number]

export const STORED_IMAGE_EXTENSION: Readonly<Record<StoredImageType, string>> = {
  "image/png": "png",
  "image/jpeg": "jpg",
  "image/gif": "gif",
  "image/webp": "webp",
}

export type ImageReference = { digest: string; mediaType: StoredImageType; size: number }

export type OpenedImage =
  | {
      readonly kind: "held"
      readonly name: string
      readonly fileName: string
      readonly image: HeldFile
    }
  | {
      readonly kind: "url"
      readonly name: string
      readonly mimeType: string
      readonly size: number
      readonly url: string
    }

export type UploadState =
  | { status: "not-started" }
  | { status: "uploading" }
  | { status: "stored"; image: ImageReference }
  | { status: "failed"; reason: UploadFailure }

export type AttachmentResourceData = {
  name: string
  mimeType: string
  size: number
  previewUrl: string
  path: string | null
}

const resourceBrand: unique symbol = Symbol("attachment resource")
export type AttachmentResource = Readonly<AttachmentResourceData> & {
  readonly [resourceBrand]: true
}
class ResourceValue implements AttachmentResource {
  declare readonly [resourceBrand]: true
  readonly #identity = undefined
  readonly name: string
  readonly mimeType: string
  readonly size: number
  readonly previewUrl: string
  readonly path: string | null

  private constructor(input: AttachmentResourceData) {
    const { name, mimeType, size, previewUrl, path } = input
    if (
      typeof name !== "string" ||
      typeof mimeType !== "string" ||
      typeof size !== "number" ||
      !Number.isSafeInteger(size) ||
      size < 0 ||
      typeof previewUrl !== "string" ||
      (path !== null && typeof path !== "string")
    )
      throw new TypeError("Invalid attachment resource metadata")
    Object.defineProperty(this, resourceBrand, { value: true })
    this.name = name
    this.mimeType = declaredMediaType(name, mimeType)
    this.size = size
    this.previewUrl = previewUrl
    this.path = path
    Object.freeze(this)
  }

  static create(input: AttachmentResourceData): AttachmentResource {
    return new ResourceValue(input)
  }

  static is(value: unknown): value is AttachmentResource {
    return (
      typeof value === "object" &&
      value !== null &&
      #identity in value &&
      Object.getPrototypeOf(value) === ResourceValue.prototype
    )
  }
}

export const AttachmentResource = ResourceValue

export type FileAttachment = {
  type: "file"
  placementId: string
  resource: AttachmentResource
  upload: UploadState
}

export type LinkedFile = { path: string }

export type ImageReferencePart = { type: "image-reference" } & ImageReference

export type LinkedFileReferencePart = { type: "file-reference"; path: string }
export type UploadedFileReference = {
  digest: string
  mediaType: string
  size: number
  name: string
}
export type UploadedFileReferencePart = UploadedFileReference & {
  type: "uploaded-file-reference"
}

export const MAX_ATTACHMENT_BYTES = 64 * 1024 * 1024
export const MAX_DRAFT_ATTACHMENT_BYTES = 128 * 1024 * 1024
export const MAX_DRAFT_ATTACHMENTS = 20
export const MAX_SENT_PREVIEW_BYTES = 64 * 1024 * 1024

export const MAX_SEND_TEXT_BYTES = 48 * 1024
export const MAX_SEND_JSON_BYTES = 56 * 1024

export function sendTextFits(text: string): boolean {
  const bytes = (value: string) => new TextEncoder().encode(value).length
  return (
    bytes(text) <= MAX_SEND_TEXT_BYTES &&
    bytes(JSON.stringify(text)) <= MAX_SEND_JSON_BYTES
  )
}
export const MAX_SEND_IMAGES = 10
export const MAX_SEND_TOTAL_IMAGE_BYTES = 10 * 1024 * 1024
export const MAX_SEND_FILES = 10
export const MAX_FILE_PATH_BYTES = 4096

const digestPattern = /^sha256:[0-9a-f]{64}$/

export function validDraftAttachments(
  content: readonly (MessagePart | AttachmentResource)[],
): boolean {
  const resources = content.flatMap((part) =>
    AttachmentResource.is(part) ? [part] : part.type === "file" ? [part.resource] : [],
  )
  const held = resources.filter((resource) => !linkedFile(resource))
  return (
    resources.length <= MAX_DRAFT_ATTACHMENTS &&
    new Set(resources).size === resources.length &&
    resources.every(
      (resource) => Number.isSafeInteger(resource.size) && resource.size >= 0,
    ) &&
    held.every((resource) => resource.size <= MAX_ATTACHMENT_BYTES) &&
    held.reduce((bytes, resource) => bytes + resource.size, 0) <=
      MAX_DRAFT_ATTACHMENT_BYTES
  )
}

const FALLBACK_MEDIA_TYPE = "application/octet-stream"

const IMAGE_TYPE_BY_EXTENSION: Readonly<Record<string, string>> = {
  png: "image/png",
  jpg: "image/jpeg",
  jpeg: "image/jpeg",
  gif: "image/gif",
  webp: "image/webp",
  svg: "image/svg+xml",
  heic: "image/heic",
  heif: "image/heif",
  avif: "image/avif",
  jxl: "image/jxl",
  psd: "image/vnd.adobe.photoshop",
  tif: "image/tiff",
  tiff: "image/tiff",
  bmp: "image/bmp",
  dng: "image/x-adobe-dng",
  cr2: "image/x-canon-cr2",
  cr3: "image/x-canon-cr3",
  nef: "image/x-nikon-nef",
  arw: "image/x-sony-arw",
  raf: "image/x-fuji-raf",
  orf: "image/x-olympus-orf",
  rw2: "image/x-panasonic-rw2",
  pef: "image/x-pentax-pef",
  srw: "image/x-samsung-srw",
}

export function declaredMediaType(name: string, browserType: string): string {
  const reported = browserType.trim().toLowerCase()
  if (reported && reported !== "application/octet-stream") return reported
  const extension = /\.([a-z0-9]+)$/i.exec(name.trim())?.[1]?.toLowerCase()
  const known = extension && Object.hasOwn(IMAGE_TYPE_BY_EXTENSION, extension)
  return (known ? IMAGE_TYPE_BY_EXTENSION[extension] : undefined) ?? FALLBACK_MEDIA_TYPE
}

export function previewableImage(mimeType: string): boolean {
  return [
    "image/png",
    "image/jpeg",
    "image/gif",
    "image/webp",
    "image/svg+xml",
    "image/bmp",
    "image/avif",
  ].includes(mimeType)
}

export function isImageFile(mimeType: string): boolean {
  return mimeType.startsWith("image/")
}

export function isVideoFile(mimeType: string): boolean {
  return mimeType.startsWith("video/")
}

export function validImageReference(value: {
  digest: unknown
  mediaType: unknown
  size: unknown
}): value is ImageReference {
  return (
    typeof value.digest === "string" &&
    digestPattern.test(value.digest) &&
    (STORED_IMAGE_TYPES as readonly unknown[]).includes(value.mediaType) &&
    Number.isSafeInteger(value.size) &&
    (value.size as number) >= 1
  )
}

export type ImageRefusal =
  | { kind: "unsupported-file"; name: string }
  | { kind: "upload-failed"; name: string }
  | { kind: "upload-in-flight" }
  | { kind: "too-many-images" }
  | { kind: "images-too-large" }
  | { kind: "too-many-files" }

export function storedImages(content: MessageContent): ImageReference[] {
  return content.flatMap((part): ImageReference[] => {
    const image =
      part.type === "image-reference"
        ? part
        : part.type === "file" && part.upload.status === "stored"
          ? part.upload.image
          : undefined
    return image
      ? [{ digest: image.digest, mediaType: image.mediaType, size: image.size }]
      : []
  })
}

export function linkedFile(file: AttachmentResource): boolean {
  return !isImageFile(file.mimeType) && file.path !== null
}

export function linkablePath(path: string): boolean {
  if (!path.startsWith("/")) return false
  if (new TextEncoder().encode(path).length > MAX_FILE_PATH_BYTES) return false
  return path
    .slice(1)
    .split("/")
    .every(
      (part) =>
        part.length > 0 &&
        part !== "." &&
        part !== ".." &&
        ![...part].some(controlCharacter),
    )
}

function controlCharacter(character: string): boolean {
  const code = character.codePointAt(0) ?? 0
  return code <= 0x1f || (code >= 0x7f && code <= 0x9f)
}

export function messageFiles(content: MessageContent): LinkedFile[] {
  return content.flatMap((part) => {
    if (part.type === "file-reference") return [{ path: part.path }]
    return part.type === "file" &&
      part.resource.path !== null &&
      linkedFile(part.resource)
      ? [{ path: part.resource.path }]
      : []
  })
}

export function messageImages(
  content: MessageContent,
): { ok: true; images: ImageReference[] } | { ok: false; refusal: ImageRefusal } {
  const parts = content.filter((part) => part.type === "file")
  const files = parts.filter((file) => !linkedFile(file.resource))
  const unsupported = files.find((file) => !isImageFile(file.resource.mimeType))
  if (unsupported)
    return {
      ok: false,
      refusal: { kind: "unsupported-file", name: unsupported.resource.name },
    }
  const failed = files.find(
    (file) =>
      file.upload.status === "failed" ||
      (file.upload.status === "stored" && !validImageReference(file.upload.image)),
  )
  if (failed)
    return { ok: false, refusal: { kind: "upload-failed", name: failed.resource.name } }
  if (files.some((file) => file.upload.status !== "stored"))
    return { ok: false, refusal: { kind: "upload-in-flight" } }
  const images = storedImages(content)
  if (images.length > MAX_SEND_IMAGES)
    return { ok: false, refusal: { kind: "too-many-images" } }
  if (images.reduce((bytes, image) => bytes + image.size, 0) > MAX_SEND_TOTAL_IMAGE_BYTES)
    return { ok: false, refusal: { kind: "images-too-large" } }
  if (messageFiles(content).length > MAX_SEND_FILES)
    return { ok: false, refusal: { kind: "too-many-files" } }
  return { ok: true, images }
}

export function humanSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KiB`
  return `${(bytes / (1024 * 1024)).toFixed(1)} MiB`
}

export function imageReferenceLabel(mimeType: StoredImageType, size: number): string {
  const kind = {
    "image/png": "PNG",
    "image/jpeg": "JPEG",
    "image/gif": "GIF",
    "image/webp": "WebP",
  }
  return `${kind[mimeType]} image, ${humanSize(size)}`
}

export function messageLabel(text: string, imageCount: number) {
  const trimmed = text.trim()
  if (trimmed) return trimmed
  if (imageCount === 0) return ""
  if (imageCount === 1) return "1 image"
  return `${imageCount} images`
}
