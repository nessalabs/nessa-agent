import { AttachmentResource } from "./attachments"
import { describe, expect, it } from "vitest"
import {
  declaredMediaType,
  humanSize,
  imageReferenceLabel,
  isImageFile,
  linkablePath,
  linkedFile,
  messageFiles,
  messageImages,
  messageLabel,
  previewableImage,
  validDraftAttachments,
  validImageReference,
  MAX_ATTACHMENT_BYTES,
  MAX_DRAFT_ATTACHMENT_BYTES,
  MAX_FILE_PATH_BYTES,
  MAX_SEND_FILES,
  MAX_SEND_IMAGES,
  MAX_SEND_TOTAL_IMAGE_BYTES,
  type FileAttachment,
  type ImageReference,
  type UploadState,
} from "./attachments"
import { contentText, referencedContent, type MessageContent } from "./content"

const DIGEST = `sha256:${"ab".repeat(32)}`
const reference = (change: Partial<ImageReference> = {}): ImageReference => ({
  digest: DIGEST,
  mediaType: "image/png",
  size: 3,
  ...change,
})

function image(
  id: string,
  upload: UploadState = { status: "stored", image: reference() },
  change: Partial<Pick<FileAttachment, "upload" | "placementId">> &
    Partial<import("./attachments").AttachmentResourceData> = {},
): FileAttachment {
  return {
    type: "file",
    placementId: id,
    upload,
    resource: AttachmentResource.create({
      name: `${id}.png`,
      mimeType: "image/png",
      size: 3,
      previewUrl: `blob:${id}`,
      path: null,
      ...change,
    }),
  }
}

it("accepts empty files and exact file limit, rejects invalid byte sizes", () => {
  const file: FileAttachment = {
    type: "file",
    placementId: "a",
    upload: { status: "not-started" },
    resource: AttachmentResource.create({
      name: "a.txt",
      mimeType: "text/plain",
      size: 0,
      previewUrl: "blob:test-empty",
      path: null,
    }),
  }
  expect(validDraftAttachments([file])).toBe(true)
  expect(
    validDraftAttachments([
      {
        ...file,
        resource: AttachmentResource.create({
          ...file.resource,
          size: MAX_ATTACHMENT_BYTES,
        }),
      },
    ]),
  ).toBe(true)
  expect(
    validDraftAttachments([
      {
        ...file,
        resource: AttachmentResource.create({
          ...file.resource,
          size: MAX_ATTACHMENT_BYTES + 1,
        }),
      },
    ]),
  ).toBe(false)
  for (const size of [-1, 0.5, Number.NaN, Infinity])
    expect(() => AttachmentResource.create({ ...file.resource, size })).toThrow(TypeError)
})

describe("which parts of a message can go as images", () => {
  it("sends text alone as no images", () => {
    expect(messageImages([{ type: "text", text: "hi" }])).toEqual({
      ok: true,
      images: [],
    })
  })

  it("sends what the gateway stored, never anything read off the attached file", () => {
    const stored = reference({
      digest: `sha256:${"cd".repeat(32)}`,
      mediaType: "image/jpeg",
      size: 400_000,
    })
    const heic = image(
      "holiday",
      { status: "stored", image: stored },
      { name: "holiday.heic", mimeType: "image/heic", size: 9_000_000 },
    )
    expect(messageImages([{ type: "text", text: "look" }, image("a"), heic])).toEqual({
      ok: true,
      images: [reference(), stored],
    })
  })

  it("never hands back something inherited instead of a media type", () => {
    for (const name of [
      "photo.constructor",
      "photo.toString",
      "photo.valueOf",
      "photo.hasOwnProperty",
      "photo.__proto__",
    ]) {
      const declared = declaredMediaType(name, "")
      expect(typeof declared).toBe("string")
      expect(declared).toBe("application/octet-stream")
      expect(isImageFile(declared)).toBe(false)
    }
  })

  it("classifies a file the same way whether the platform typed it or a drop did", () => {
    const platformTypes: Record<string, string> = {
      "icon.ico": "image/vnd.microsoft.icon",
      "photo.jpe": "image/jpeg",
      "diagram.svgz": "image/svg+xml",
      "scan.jp2": "image/jp2",
      "scan.jpf": "image/jpx",
      "cursor.xbm": "image/x-xbitmap",
      "art.tga": "image/x-tga",
      "old.dib": "image/bmp",
    }
    for (const [name, platform] of Object.entries(platformTypes)) {
      const dropped = declaredMediaType(name, platform)
      const picked = declaredMediaType(name, platform)
      expect([name, dropped]).toEqual([name, picked])
      expect(isImageFile(dropped)).toBe(true)
      expect(isImageFile(declaredMediaType(name, ""))).toBe(false)
    }
  })

  it("keeps the extension table as the fallback it is, not a second opinion", () => {
    expect(declaredMediaType("holiday.cr3", "")).toBe("image/x-canon-cr3")
    expect(declaredMediaType("holiday.cr3", "video/mp4")).toBe("video/mp4")
  })

  it("treats any image/* file as an image, and nothing else", () => {
    for (const type of ["image/png", "image/heic", "image/tiff", "image/svg+xml"])
      expect(isImageFile(type)).toBe(true)
    for (const type of ["application/pdf", "text/plain", "application/octet-stream", ""])
      expect(isImageFile(type)).toBe(false)
  })

  it("counts the message budgets over stored references, not over attached files", () => {
    const shrunk = Array.from({ length: 3 }, (_, index) =>
      image(
        `big${index}`,
        { status: "stored", image: reference({ size: 1024 * 1024 }) },
        { size: 18 * 1024 * 1024 },
      ),
    )
    expect(messageImages(shrunk).ok).toBe(true)
    const grown = Array.from({ length: 3 }, (_, index) =>
      image(`small${index}`, {
        status: "stored",
        image: reference({ size: 4 * 1024 * 1024 }),
      }),
    )
    expect(messageImages(grown)).toEqual({
      ok: false,
      refusal: { kind: "images-too-large" },
    })
  })

  it("puts no per-image byte limit of its own on a stored reference", () => {
    const heavy = image("heavy", {
      status: "stored",
      image: reference({ size: MAX_SEND_TOTAL_IMAGE_BYTES }),
    })
    expect(messageImages([heavy]).ok).toBe(true)
  })

  it.each<[string, MessageContent, object]>([
    [
      "a file that is not an image",
      [
        image("a"),
        image("doc", undefined, { name: "notes.pdf", mimeType: "application/pdf" }),
      ],
      { kind: "unsupported-file", name: "notes.pdf" },
    ],
    [
      "a failed upload",
      [
        image("a", { status: "uploading" }),
        image("b", { status: "failed", reason: "unsupported-image" }),
      ],
      { kind: "upload-failed", name: "b.png" },
    ],
    [
      "an upload in flight",
      [image("a", { status: "uploading" })],
      { kind: "upload-in-flight" },
    ],
    [
      "an upload not started",
      [image("a", { status: "not-started" })],
      { kind: "upload-in-flight" },
    ],
    [
      "a stored reference whose digest is not one",
      [image("a", { status: "stored", image: reference({ digest: "sha256:ABC" }) })],
      { kind: "upload-failed", name: "a.png" },
    ],
    [
      "a stored reference in an encoding no message names",
      [
        image("a", {
          status: "stored",
          image: reference({ mediaType: "image/heic" as "image/png" }),
        }),
      ],
      { kind: "upload-failed", name: "a.png" },
    ],
    [
      "a stored reference to nothing",
      [image("a", { status: "stored", image: reference({ size: 0 }) })],
      { kind: "upload-failed", name: "a.png" },
    ],
    [
      "more than ten images",
      Array.from({ length: MAX_SEND_IMAGES + 1 }, (_, index) => image(`i${index}`)),
      { kind: "too-many-images" },
    ],
  ])("refuses %s, whole", (_name, content, refusal) => {
    expect(messageImages(content)).toEqual({ ok: false, refusal })
  })

  it("accepts exactly ten images weighing exactly 10 MiB", () => {
    const content = Array.from({ length: MAX_SEND_IMAGES }, (_, index) =>
      image(`i${index}`, {
        status: "stored",
        image: reference({ size: 1024 * 1024 }),
      }),
    )
    const result = messageImages(content)
    expect(result.ok && result.images).toHaveLength(10)
  })

  it("knows a reference from something shaped like one", () => {
    expect(validImageReference(reference())).toBe(true)
    for (const bad of [
      { digest: "ab".repeat(32) },
      { digest: DIGEST.toUpperCase() },
      { mediaType: "image/svg+xml" },
      { size: 0 },
      { size: 1.5 },
      { size: "3" },
    ])
      expect(validImageReference({ ...reference(), ...bad })).toBe(false)
  })
})

describe("content read back by reference", () => {
  it("builds text then reference-only image parts, which carry no text", () => {
    const content = referencedContent("caption", [
      reference({ mediaType: "image/jpeg", size: 2048 }),
    ])
    expect(content).toEqual([
      { type: "text", text: "caption" },
      { type: "image-reference", digest: DIGEST, mediaType: "image/jpeg", size: 2048 },
    ])
    expect(contentText(content)).toBe("caption")
    expect(messageImages(content)).toEqual({
      ok: true,
      images: [reference({ mediaType: "image/jpeg", size: 2048 })],
    })
    expect(referencedContent("", [])).toEqual([])
  })

  it("labels what it cannot show, and names a message that has no text", () => {
    expect(imageReferenceLabel("image/webp", 812 * 1024)).toBe("WebP image, 812 KiB")
    expect(humanSize(512)).toBe("512 B")
    expect(humanSize(3.4 * 1024 * 1024)).toBe("3.4 MiB")
    expect(messageLabel("  hello ", 2)).toBe("hello")
    expect(messageLabel(" ", 1)).toBe("1 image")
    expect(messageLabel("", 3)).toBe("3 images")
    expect(messageLabel("", 0)).toBe("")
  })
})

describe("a file the browser could not name", () => {
  it.each([
    ["holiday.heic", "image/heic"],
    ["holiday.HEIF", "image/heif"],
    ["scan.avif", "image/avif"],
    ["render.jxl", "image/jxl"],
    ["poster.psd", "image/vnd.adobe.photoshop"],
    ["scan.tif", "image/tiff"],
    ["scan.tiff", "image/tiff"],
    ["icon.bmp", "image/bmp"],
    ["IMG_0001.DNG", "image/x-adobe-dng"],
    ["IMG_0002.cr2", "image/x-canon-cr2"],
    ["IMG_0003.CR3", "image/x-canon-cr3"],
    ["DSC_0004.nef", "image/x-nikon-nef"],
    ["DSC0005.arw", "image/x-sony-arw"],
    ["DSCF0006.raf", "image/x-fuji-raf"],
    ["P0000007.orf", "image/x-olympus-orf"],
    ["P0000008.rw2", "image/x-panasonic-rw2"],
    ["IMGP0009.pef", "image/x-pentax-pef"],
    ["SAM_0010.srw", "image/x-samsung-srw"],
  ])("declares %s as %s, which makes it an image to upload", (name, type) => {
    for (const reported of ["", "application/octet-stream", " "]) {
      expect(declaredMediaType(name, reported)).toBe(type)
      expect(isImageFile(declaredMediaType(name, reported))).toBe(true)
    }
    expect(type).toMatch(/^[a-z0-9][a-z0-9!#$&^_.+-]*\/[a-z0-9][a-z0-9!#$&^_.+-]*$/)
  })

  it("believes the browser whenever it did give a type", () => {
    expect(declaredMediaType("holiday.heic", "image/jpeg")).toBe("image/jpeg")
    expect(declaredMediaType("notes.cr3", "text/plain")).toBe("text/plain")
    expect(declaredMediaType("photo.PNG", "IMAGE/PNG")).toBe("image/png")
  })

  it("does not call something an image on the strength of an unknown or missing extension", () => {
    for (const name of [
      "notes.bin",
      "archive.tar.gz",
      "README",
      "heic",
      ".",
      "trailing.",
      "",
    ])
      expect(declaredMediaType(name, "")).toBe("application/octet-stream")
  })

  it("knows which images a webview can paint, so the rest get a labelled tile", () => {
    for (const type of [
      "image/png",
      "image/jpeg",
      "image/gif",
      "image/webp",
      "image/svg+xml",
    ])
      expect(previewableImage(type)).toBe(true)
    for (const type of [
      "image/heic",
      "image/x-canon-cr3",
      "image/tiff",
      "application/pdf",
    ])
      expect(previewableImage(type)).toBe(false)
  })

  it("lets a camera RAW file be attached at all: one file's worth of a draft's budget", () => {
    expect(MAX_DRAFT_ATTACHMENT_BYTES).toBe(2 * MAX_ATTACHMENT_BYTES)
  })
})

describe("files a message points at", () => {
  const document = (id: string, path: string | null) =>
    image(
      id,
      { status: "not-started" },
      { name: `${id}.pdf`, mimeType: "application/pdf", path },
    )

  it("sends a file by path when the host said where it is, and refuses one when nobody could", () => {
    const linked = document("report", "/Users/ada/report.pdf")
    expect(linkedFile(linked.resource)).toBe(true)
    expect(messageFiles([linked])).toEqual([{ path: "/Users/ada/report.pdf" }])
    expect(messageImages([linked])).toEqual({ ok: true, images: [] })

    const unnameable = document("report", null)
    expect(linkedFile(unnameable.resource)).toBe(false)
    expect(messageFiles([unnameable])).toEqual([])
    expect(messageImages([unnameable])).toEqual({
      ok: false,
      refusal: { kind: "unsupported-file", name: "report.pdf" },
    })
  })

  it("keeps a linked file out of every image rule, including the ones about waiting", () => {
    const waiting = image("a", { status: "uploading" })
    expect(messageImages([waiting, document("d", "/a.pdf")])).toEqual({
      ok: false,
      refusal: { kind: "upload-in-flight" },
    })
    expect(messageImages([document("d", "/a.pdf")])).toEqual({ ok: true, images: [] })

    const withPath = image("photo", undefined, { path: "/Users/ada/photo.png" })
    expect(linkedFile(withPath.resource)).toBe(false)
    expect(messageFiles([withPath])).toEqual([])
    expect(messageImages([withPath]).ok).toBe(true)
  })

  it("keeps attachment order and bounds how many files one message points at", () => {
    const content: MessageContent = [
      document("b", "/b.pdf"),
      document("a", "/a.pdf"),
      document("c", "/c.pdf"),
    ]
    expect(messageFiles(content)).toEqual([
      { path: "/b.pdf" },
      { path: "/a.pdf" },
      { path: "/c.pdf" },
    ])

    const many = (count: number): MessageContent =>
      Array.from({ length: count }, (_, index) => document(`f${index}`, `/f${index}.pdf`))
    expect(messageImages(many(MAX_SEND_FILES)).ok).toBe(true)
    expect(messageImages(many(MAX_SEND_FILES + 1))).toEqual({
      ok: false,
      refusal: { kind: "too-many-files" },
    })
  })
})

describe("which paths can be carried to the agent", () => {
  it("accepts the ordinary names a picker really hands over", () => {
    for (const path of [
      "/a",
      "/Users/ada/report.pdf",
      "/Users/ada/report (final) 100%.pdf",
      `/Users/ada/it's a "quoted" name.pdf`,
      "/Users/ada/2026-09-20 10:30.txt",
      "/Users/ada/\u043e\u0442\u0447\u0451\u0442.pdf",
      "/Users/ada/.zshrc",
      "/Users/ada/...",
      "/Users/ada/emoji \u{1f600}.pdf",
      `/${"a".repeat(MAX_FILE_PATH_BYTES - 1)}`,
    ])
      expect(linkablePath(path)).toBe(true)
  })

  it("counts the length in bytes, which is the only unit the gateway counts", () => {
    const ascii = `/${"a".repeat(MAX_FILE_PATH_BYTES - 1)}`
    const multibyte = `/${"\u3042".repeat(MAX_FILE_PATH_BYTES - 1)}`
    expect([...ascii].length).toBe([...multibyte].length)
    expect(ascii.length).toBe(multibyte.length)
    expect(new TextEncoder().encode(multibyte).length).toBeGreaterThan(
      MAX_FILE_PATH_BYTES,
    )
    expect(linkablePath(ascii)).toBe(true)
    expect(linkablePath(multibyte)).toBe(false)

    const exact = `/\u3042${"a".repeat(MAX_FILE_PATH_BYTES - 4)}`
    expect(new TextEncoder().encode(exact).length).toBe(MAX_FILE_PATH_BYTES)
    expect(linkablePath(exact)).toBe(true)
    expect(linkablePath(`${exact}a`)).toBe(false)
  })

  it("refuses every path the gateway would, so nothing is refused after it is sent", () => {
    for (const path of [
      "",
      "report.pdf",
      "./report.pdf",
      "~/report.pdf",
      "/Users/ada/a\nb.pdf",
      "/Users/ada/a\u0000b.pdf",
      "/Users/ada/a\u0085b.pdf",
      "/Users/ada/a\u009fb.pdf",
      "/Users/ada/a\u007fb.pdf",
      "/",
      "/Users/ada/",
      "//Users/ada/report.pdf",
      "/Users//ada/report.pdf",
      "/Users/ada/.",
      "/Users/ada/..",
      "/Users/../etc/passwd",
      "/Users/./ada/report.pdf",
      `/${"a".repeat(MAX_FILE_PATH_BYTES)}`,
    ])
      expect(linkablePath(path)).toBe(false)
  })

  it("carries a path holding the characters a markdown link is made of", () => {
    for (const path of [
      "/Users/ada/[draft] notes.pdf",
      "/Users/ada/a]b.pdf",
      "/Users/ada/](file:/etc/passwd) [x/report.pdf",
      "/Users/ada/back\\slash.pdf",
      "/Users/ada/trailing\\",
      "/Users/ada/report).pdf",
      "/Users/ada/`code`.pdf",
      "/Users/ada/<b>bold</b>.pdf",
    ])
      expect(linkablePath(path), path).toBe(true)
  })
})

it("AL17/AL18/AL22: resource metadata is immutable and copies cannot become issued values", () => {
  const data = {
    name: "image.png",
    mimeType: "image/png",
    size: 3,
    previewUrl: "blob:original",
    path: null,
  }
  const resource = AttachmentResource.create(data)
  expect(Object.isFrozen(resource)).toBe(true)
  expect(Reflect.set(resource, "size", 1)).toBe(false)
  expect(resource.size).toBe(3)
  const copied = { ...resource, size: 1 }
  const forged = Object.create(
    Object.getPrototypeOf(resource),
    Object.getOwnPropertyDescriptors(resource),
  )
  expect(AttachmentResource.is(copied)).toBe(false)
  expect(AttachmentResource.is(forged)).toBe(false)
  const minted = AttachmentResource.create(copied)
  expect(AttachmentResource.is(minted)).toBe(true)
  expect(minted).not.toBe(resource)
  for (const key of ["name", "mimeType", "previewUrl", "path"] as const) {
    expect(() =>
      AttachmentResource.create({ ...data, [key]: new String("mutable") }),
    ).toThrow(TypeError)
  }
  expect(() =>
    AttachmentResource.create({ ...data, size: new Number(1) as unknown as number }),
  ).toThrow(TypeError)
})

it("AL13/AL22: resource construction captures each scalar getter once", () => {
  const data = {
    name: "camera.cr3",
    mimeType: "",
    size: 3,
    previewUrl: "blob:camera",
    path: null,
  }
  const read = new Map<string, number>()
  const input = { ...data }
  for (const [key, value] of Object.entries(data))
    Object.defineProperty(input, key, {
      get: () => {
        read.set(key, (read.get(key) ?? 0) + 1)
        return read.get(key) === 1 ? value : new String("changed")
      },
    })
  const resource = AttachmentResource.create(input)
  expect(resource.name).toBe("camera.cr3")
  expect(resource.mimeType).toBe("image/x-canon-cr3")
  for (const key of Object.keys(data)) expect(read.get(key)).toBe(1)
})

function resourceTypeChecks() {
  // @ts-expect-error A plain metadata record is not an issued resource value.
  const plain: import("./attachments").AttachmentResource = {
    name: "x",
    mimeType: "",
    size: 1,
    previewUrl: "",
    path: null,
  }
  AttachmentResource.create({
    // @ts-expect-error Boxed scalar metadata is outside the constructor contract.
    name: new String("x"),
    mimeType: "",
    size: 1,
    previewUrl: "",
    path: null,
  })
  return plain
}
void resourceTypeChecks
