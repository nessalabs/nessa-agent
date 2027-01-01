// @vitest-environment jsdom
import { MAX_IMAGE_ATTACHMENT_BYTES } from "@nessa/client/internal"
import * as React from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import type { HeldFileReader } from "../application/ports"
import type { PublishedFile } from "../model"
import { HeldFilesProvider } from "./held-files"
import { PublishedFiles } from "./published-files"

const clip: PublishedFile = {
  turnId: "one",
  name: "walkthrough.mp4",
  digest: `sha256:${"a".repeat(64)}`,
  mediaType: "video/mp4",
  size: MAX_IMAGE_ATTACHMENT_BYTES,
}
const long: PublishedFile = { ...clip, size: MAX_IMAGE_ATTACHMENT_BYTES + 1 }

let container: HTMLDivElement
let root: Root
let read: ReturnType<typeof vi.fn<HeldFileReader>>

async function render(file: PublishedFile) {
  await React.act(async () => {
    root.render(
      <HeldFilesProvider read={read} save={async () => "saved"}>
        <PublishedFiles conversationId="c" files={[file]} />
      </HeldFilesProvider>,
    )
  })
  await settle()
}

const settle = () =>
  React.act(async () => new Promise((resolve) => setTimeout(resolve, 0)))
const video = () => container.querySelector("video")
const button = (label: string) =>
  container.querySelector<HTMLButtonElement>(`button[aria-label="${label}"]`)

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  let made = 0
  URL.createObjectURL = (() => `blob:test/${++made}`) as typeof URL.createObjectURL
  URL.revokeObjectURL = (() => {}) as typeof URL.revokeObjectURL
  read = vi.fn<HeldFileReader>(async () => new Blob(["film"]))
  container = document.createElement("div")
  document.body.appendChild(container)
  root = createRoot(container)
})

afterEach(async () => {
  await React.act(async () => root.unmount())
  container.remove()
})

it("[CHATVIDEO-002|test|a-video-does-not-start-by-itself] a published video is a player with controls that waits for the person", async () => {
  await render(clip)
  expect(video()?.getAttribute("src")).toBe("blob:test/1")
  expect(video()?.controls).toBe(true)
  expect(video()?.autoplay).toBe(false)
  expect(video()?.getAttribute("aria-label")).toBe("walkthrough.mp4")
  expect(button("Save walkthrough.mp4")).not.toBeNull()
})

it("[CHATVIDEO-003|test|a-large-video-waits-for-play] a large video is read only after Play, and then starts", async () => {
  await render(long)
  expect(read).not.toHaveBeenCalled()
  expect(video()).toBeNull()
  let arrive = (_: Blob) => {}
  read.mockImplementation(() => new Promise((resolve) => (arrive = resolve)))
  const started = vi.fn()
  container.addEventListener("play", started, { capture: true })
  await React.act(async () => button("Play walkthrough.mp4")?.click())
  expect(started).toHaveBeenCalledOnce()
  expect(container.textContent).toContain("Loading video…")
  expect(document.activeElement?.getAttribute("aria-label")).toBe(
    "walkthrough.mp4 player",
  )
  await React.act(async () => arrive(new Blob(["film"])))
  await settle()
  expect(read).toHaveBeenCalledOnce()
  const play = vi.fn(async () => {})
  Object.defineProperty(video(), "play", { value: play })
  expect(video()?.autoplay).toBe(false)
  expect(play).not.toHaveBeenCalled()
  await React.act(async () => video()?.dispatchEvent(new Event("loadedmetadata")))
  expect(play).toHaveBeenCalledOnce()
})

it("[CHATVIDEO-004|test|an-unplayable-video-says-so] a video that can't be played says so and can still be saved", async () => {
  await render(clip)
  await React.act(async () => video()?.dispatchEvent(new Event("error")))
  expect(video()).toBeNull()
  expect(container.textContent).toContain("This video can’t play here")
  expect(button("Save walkthrough.mp4")).not.toBeNull()
})

it("[CHATVIDEO-003|test|retry-keeps-the-keyboards-place] Retry on a video that could not be read keeps the keyboard's place", async () => {
  read.mockRejectedValueOnce(new Error("away"))
  await render(clip)
  const retry = [...container.querySelectorAll("button")].find(
    (each) => each.textContent === "Retry",
  )
  retry?.focus()
  await React.act(async () => retry?.click())
  await settle()
  expect(video()).not.toBeNull()
  expect(document.activeElement?.getAttribute("aria-label")).toBe(
    "walkthrough.mp4 player",
  )
})
