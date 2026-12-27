import { AttachmentResource } from "../../conversation/testing"
// @vitest-environment jsdom
import * as React from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"

vi.mock("../../conversation", () => import("../../conversation/testing"))

import type { FileAttachment } from "../../conversation/testing"
import type { AttachmentRefusal } from "../application/attachment-notice"
import { AttachmentNotices, AttachmentReadingStatus } from "./attachment-notices"

const retryUploads = vi.fn()
const chooseFiles = vi.fn()
const dismissRefusal = vi.fn()

const file = (
  id: string,
  upload: FileAttachment["upload"],
  mimeType = "image/png",
): FileAttachment => ({
  type: "file",
  placementId: id,
  upload,
  resource: AttachmentResource.create({
    name: `${id}.png`,
    mimeType,
    size: 3,
    previewUrl: "blob:test",
    path: null,
  }),
})

let container: HTMLDivElement
let root: Root

async function show(input: {
  refusal?: AttachmentRefusal | null
  files?: readonly FileAttachment[]
  imageInput?: boolean | undefined
}) {
  await React.act(async () => {
    root.render(
      React.createElement(AttachmentNotices, {
        canChoosePaths: true,
        refusal: input.refusal ?? null,
        files: input.files ?? [],
        imageInput: input.imageInput,
        onRetryUploads: retryUploads,
        onChooseFiles: chooseFiles,
        onDismissRefusal: dismissRefusal,
      }),
    )
  })
}

const announced = () =>
  [...container.querySelectorAll("[aria-live]")].map((region) => region.textContent ?? "")
const buttons = (label: string) => [
  ...container.querySelectorAll<HTMLButtonElement>(`[aria-label="${label}"]`),
]
const button = (label: string) => buttons(label)[0]

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  window.matchMedia = ((query: string) => ({
    matches: false,
    media: query,
    addEventListener: () => {},
    removeEventListener: () => {},
  })) as unknown as typeof window.matchMedia
  vi.clearAllMocks()
  container = document.createElement("div")
  document.body.appendChild(container)
  root = createRoot(container)
})

afterEach(async () => {
  await React.act(async () => root.unmount())
  container.remove()
})

it("says nothing at all when there is nothing to say", async () => {
  await show({})
  expect(announced()).toEqual([])
})

it("announces the title and the line through a live region", async () => {
  await show({
    refusal: {
      reason: "file-too-large",
      files: [{ name: "holiday.mp4", type: "video/mp4" }],
    },
  })
  const region = container.querySelector("[aria-live]")
  expect(region?.getAttribute("aria-live")).toBe("polite")
  expect(region?.getAttribute("aria-atomic")).toBe("true")
  expect(region?.textContent).toContain("File is too large")
  expect(region?.textContent).toContain("64 MiB")
  expect(buttons("Choose files")).toHaveLength(1)
  expect(buttons("Retry")).toHaveLength(0)
  expect(button("Dismiss notification")).toBeDefined()
})

it("shows a refusal and a failed upload together, each keeping its own action", async () => {
  await show({
    refusal: {
      reason: "file-too-large",
      files: [{ name: "holiday.mp4", type: "video/mp4" }],
    },
    files: [file("b", { status: "failed", reason: "unavailable" })],
    imageInput: true,
  })
  const [draft, refusal] = announced()
  expect(draft).toContain("Image didn't upload")
  expect(refusal).toContain("File is too large")
  expect(refusal).toContain("holiday.mp4")

  await React.act(async () => {
    button("Retry")!.click()
  })
  expect(retryUploads).toHaveBeenCalledExactlyOnceWith(["b"])

  expect(buttons("Dismiss notification")).toHaveLength(1)
  await React.act(async () => {
    button("Dismiss notification")!.click()
  })
  expect(dismissRefusal).toHaveBeenCalledOnce()
})

it("offers the picker, and opens it, where choosing the files again could help", async () => {
  await show({ refusal: { reason: "unreadable-files" } })
  const choose = button("Choose files")
  expect(choose).toBeDefined()
  await React.act(async () => {
    choose!.click()
  })
  expect(chooseFiles).toHaveBeenCalledOnce()
  expect(retryUploads).not.toHaveBeenCalled()
})

it("does not let a fact about the draft be put away", async () => {
  await show({ files: [file("n", { status: "not-started" }, "application/pdf")] })
  expect(announced()[0]).toContain("File can't be sent")
  expect(buttons("Dismiss notification")).toHaveLength(0)
})

it("has the reading region on the page before the reading starts", async () => {
  await React.act(async () => {
    root.render(React.createElement(AttachmentReadingStatus, { reading: false }))
  })
  const region = container.querySelector("[aria-live]")
  expect(region).not.toBeNull()
  expect(region?.textContent).toBe("")
  await React.act(async () => {
    root.render(React.createElement(AttachmentReadingStatus, { reading: true }))
  })
  expect(container.querySelector("[aria-live]")).toBe(region)
  expect(region?.textContent).toBe("Getting files ready…")
  expect(region?.className).toContain("sr-only")
})
