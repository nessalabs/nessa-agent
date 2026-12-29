export interface DraftImage {
  readonly id: string
  readonly kind: "image" | "file"
  readonly name: string
  readonly mimeType: string
  readonly size: number
  readonly url: string
  readonly lost?: true
}

export function isFileLost(images: readonly DraftImage[] | undefined): boolean {
  return images?.some((image) => image.lost) ?? false
}

export interface DraftImageLimits {
  readonly images: number
  readonly bytes: number
  readonly totalBytes: number
  readonly types: readonly string[]
  readonly files: number
  readonly fileBytes: number
}

export type DraftImageRefusal =
  | "too-many"
  | "too-large"
  | "too-heavy"
  | "too-many-files"
  | "too-heavy-files"
  | "empty"
  | "unsupported"

export function draftKind(
  mimeType: string,
  limits: Pick<DraftImageLimits, "types">,
): DraftImage["kind"] {
  return limits.types.includes(mimeType) ? "image" : "file"
}

export function draftImagesRefusal(
  held: readonly Pick<DraftImage, "size" | "kind">[],
  offered: readonly Pick<DraftImage, "size" | "kind" | "mimeType">[],
  limits: DraftImageLimits,
): DraftImageRefusal | null {
  if (
    offered.some((draft) => draft.kind === "file" && draft.mimeType.startsWith("image/"))
  )
    return "unsupported"
  if (offered.some((draft) => draft.size === 0)) return "empty"
  const all = [...held, ...offered]
  const images = all.filter((draft) => draft.kind === "image")
  const files = all.filter((draft) => draft.kind === "file")
  if (images.length > limits.images) return "too-many"
  if (offered.some((draft) => draft.kind === "image" && draft.size > limits.bytes))
    return "too-large"
  if (sizeOf(images) > limits.totalBytes) return "too-heavy"
  if (files.length > limits.files) return "too-many-files"
  if (sizeOf(files) > limits.fileBytes) return "too-heavy-files"
  return null
}

const sizeOf = (drafts: readonly Pick<DraftImage, "size">[]) =>
  drafts.reduce((sum, draft) => sum + draft.size, 0)

export function imagesLine(
  images: readonly Pick<DraftImage, "kind" | "name">[] | undefined,
): string {
  const count = images?.length ?? 0
  if (count === 0) return ""
  if (images?.some((draft) => draft.kind === "file"))
    return count === 1 && images[0] ? images[0].name : `${count} attachments`
  return count === 1 ? "Image" : `${count} images`
}
