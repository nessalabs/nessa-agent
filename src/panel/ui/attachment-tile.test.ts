import { AttachmentResource } from "../../conversation/testing"
// @vitest-environment jsdom
import * as React from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"

vi.mock("../../conversation", () => import("../../conversation/testing"))

import type { FileAttachment } from "../../conversation/testing"
import { AttachmentTile } from "./attachment-tile"

const file = (upload: FileAttachment["upload"]): FileAttachment => ({
  type: "file",
  placementId: "f",
  upload,
  resource: AttachmentResource.create({
    name: "photo.png",
    mimeType: "image/png",
    size: 3,
    previewUrl: "blob:test",
    path: null,
  }),
})

let container: HTMLDivElement
let root: Root

async function show(upload: FileAttachment["upload"]) {
  await React.act(async () => {
    root.render(
      React.createElement(AttachmentTile, {
        file: file(upload),
        onOpen: vi.fn(),
        onRemove: vi.fn(),
        onRetry: vi.fn(),
      }),
    )
  })
}

const ring = () => container.querySelector(".nessa-upload-ring")
const picture = () => container.querySelector("img")

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  container = document.createElement("div")
  document.body.appendChild(container)
  root = createRoot(container)
})

afterEach(async () => {
  await React.act(async () => root.unmount())
  container.remove()
})

it("puts the band on the tile's edge while the bytes go, and leaves the picture alone", async () => {
  await show({ status: "uploading" })
  expect(ring()?.getAttribute("data-state")).toBe("uploading")
  expect(ring()?.getAttribute("role")).toBe("status")
  expect(picture()?.getAttribute("src")).toBe("blob:test")
  expect(container.querySelector(".opacity-60")).toBeNull()
})

it("answers once in green when the gateway has the image", async () => {
  await show({ status: "uploading" })
  await show({
    status: "stored",
    image: { digest: "sha256:0", mediaType: "image/png", size: 1 },
  })
  expect(ring()?.getAttribute("data-state")).toBe("settled")
  expect(ring()?.getAttribute("role")).toBeNull()
})

it("takes the green back as soon as the file is doing something else", async () => {
  await show({ status: "uploading" })
  await show({
    status: "stored",
    image: { digest: "sha256:0", mediaType: "image/png", size: 1 },
  })
  expect(ring()?.getAttribute("data-state")).toBe("settled")
  await show({ status: "uploading" })
  expect(ring()?.getAttribute("data-state")).toBe("uploading")
  await show({ status: "failed", reason: "unavailable" })
  expect(ring()).toBeNull()
})

it("says nothing on a tile that was already stored when it arrived", async () => {
  await show({
    status: "stored",
    image: { digest: "sha256:0", mediaType: "image/png", size: 1 },
  })
  expect(ring()).toBeNull()
  await show({ status: "not-started" })
  expect(ring()).toBeNull()
  expect(container.querySelector(".opacity-60")).not.toBeNull()
})
