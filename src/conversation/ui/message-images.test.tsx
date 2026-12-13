// @vitest-environment jsdom
import * as React from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import type { HeldFileReader } from "../application/ports"
import type { MessageContent, OpenedImage, PublishedFile } from "../model"
import { HeldFilesProvider } from "./held-files"
import { MessageImages } from "./message-images"
import { PublishedFiles } from "./published-files"

const digest = (letter: string) => `sha256:${letter.repeat(64)}`
const referenced: MessageContent = [
  { type: "image-reference", digest: digest("d"), mimeType: "image/png", size: 3 },
]
const chart: PublishedFile = {
  executionId: "two",
  name: "chart.png",
  digest: digest("b"),
  mimeType: "image/png",
  size: 3,
}

let container: HTMLDivElement
let root: Root

async function render(node: React.ReactNode) {
  const read = vi.fn<HeldFileReader>(async () => new Blob(["png"]))
  await React.act(async () => {
    root.render(
      <HeldFilesProvider read={read} save={async () => "saved"}>
        {node}
      </HeldFilesProvider>,
    )
  })
  await React.act(async () => new Promise((resolve) => setTimeout(resolve, 0)))
}

const openButtons = () =>
  [...container.querySelectorAll("button")].filter((button) =>
    button.getAttribute("aria-label")?.startsWith("Open "),
  )

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  let made = 0
  URL.createObjectURL = (() => `blob:test/${++made}`) as typeof URL.createObjectURL
  URL.revokeObjectURL = (() => {}) as typeof URL.revokeObjectURL
  container = document.createElement("div")
  document.body.appendChild(container)
  root = createRoot(container)
})

afterEach(async () => {
  await React.act(async () => root.unmount())
  container.remove()
})

it("[CHATIMG-002|test|held-image-opens] a held image is a button that opens it by its reference", async () => {
  const onOpen = vi.fn<(image: OpenedImage) => void>()
  await render(<MessageImages content={referenced} conversationId="c" onOpen={onOpen} />)
  const [button, ...more] = openButtons()
  expect(more).toEqual([])
  expect(button?.getAttribute("aria-label")).toBe("Open PNG image, 3 B")
  await React.act(async () => button?.click())
  expect(onOpen).toHaveBeenCalledWith({
    kind: "held",
    name: "PNG image, 3 B",
    fileName: "image.png",
    image: { digest: digest("d"), mimeType: "image/png", size: 3 },
  })
})

it("[CHATIMG-002|test|held-image-opens] without a way to open, the tile stays a picture", async () => {
  await render(<MessageImages content={referenced} conversationId="c" />)
  expect(openButtons()).toEqual([])
  expect(container.querySelector("img")?.getAttribute("alt")).toBe("PNG image, 3 B")
})

it("[CHATIMG-003|test|published-picture-opens-its-version] a published picture is a button that opens that version by its reference", async () => {
  const onOpen = vi.fn<(image: OpenedImage) => void>()
  await render(<PublishedFiles conversationId="c" files={[chart]} onOpen={onOpen} />)
  const [button, ...more] = openButtons()
  expect(more).toEqual([])
  expect(button?.getAttribute("aria-label")).toBe("Open chart.png")
  await React.act(async () => button?.click())
  expect(onOpen).toHaveBeenCalledWith({
    kind: "held",
    name: "chart.png",
    fileName: "chart.png",
    image: { digest: chart.digest, mimeType: "image/png", size: 3 },
  })
})

it("[CHATIMG-003|test|published-picture-opens-its-version] without a way to open, a published picture stays a picture", async () => {
  await render(<PublishedFiles conversationId="c" files={[chart]} />)
  expect(openButtons()).toEqual([])
  expect(container.querySelector("img")?.getAttribute("alt")).toBe("chart.png")
})
