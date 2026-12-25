// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, expect, it, vi } from "vitest"
import { AttachmentResource, type FileAttachment } from "../../conversation"
import AttachmentPreview from "./attachment-preview"

const picture = "https://evil.example/p.gif?d=SECRET"

afterEach(() => vi.unstubAllGlobals())

it("CHATIMG-005: an attached Markdown file asks no host it names until the picture is pressed", async () => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  const text = `![Plan](${picture}) and [the site](https://named.example/a)`
  vi.stubGlobal("fetch", async () => new Response(text))
  const file: FileAttachment = {
    type: "file",
    placementId: "preview",
    upload: { status: "not-started" },
    resource: AttachmentResource.create({
      name: "notes.md",
      mimeType: "text/markdown",
      size: text.length,
      previewUrl: "blob:notes",
      path: null,
    }),
  }
  const host = document.createElement("div")
  const root = createRoot(host)
  await act(async () => root.render(<AttachmentPreview file={file} />))
  await vi.waitFor(async () => {
    await act(async () => {})
    expect(host.textContent).toContain("the site")
  })
  expect(host.querySelectorAll("img")).toHaveLength(0)
  await act(async () =>
    host.querySelector<HTMLButtonElement>("[data-remote-image]")?.click(),
  )
  expect([...host.querySelectorAll("img")].map((image) => image.src)).toEqual([picture])
  await act(async () => root.unmount())
})
